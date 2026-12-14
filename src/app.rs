//! The egui user interface of AYMS Hash Checker.

use std::path::PathBuf;
use std::time::Duration;

use eframe::egui::{self, Color32, RichText, Stroke};

use ayms_hash_checker::checksum_file::{
    checksum_file_content, find_entry_for_file, parse_checksum_file,
};
use ayms_hash_checker::export::ExportData;
use ayms_hash_checker::format::{
    bytes_per_second, estimate_remaining, format_duration, format_file_size,
};
use ayms_hash_checker::hashing::{self, Algorithm, CompareOutcome, HashResults};
use ayms_hash_checker::i18n::{Language, Texts};

use crate::context_menu;
use crate::job::{FileSlot, JobState};

/// How often the window repaints while a calculation is running,
/// so the progress bar moves smoothly without wasting CPU time.
const PROGRESS_REPAINT_INTERVAL: Duration = Duration::from_millis(100);

/// Colour used for successful comparisons.
const MATCH_COLOR: Color32 = Color32::from_rgb(46, 160, 67);

/// Keys in the settings file (stored by eframe in %APPDATA%).
const LANGUAGE_STORAGE_KEY: &str = "language";
const THEME_STORAGE_KEY: &str = "theme";

const REPOSITORY_URL: &str = "https://github.com/AYMS-Digital/AYMS-Hash-Checker";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    File,
    Text,
    CompareFiles,
}

/// Light/dark appearance chosen in the settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ThemeChoice {
    System,
    Light,
    Dark,
}

impl ThemeChoice {
    const ALL: [ThemeChoice; 3] = [ThemeChoice::System, ThemeChoice::Light, ThemeChoice::Dark];

    fn label(self, texts: &Texts) -> &'static str {
        match self {
            ThemeChoice::System => texts.theme_system,
            ThemeChoice::Light => texts.theme_light,
            ThemeChoice::Dark => texts.theme_dark,
        }
    }

    fn storage_code(self) -> &'static str {
        match self {
            ThemeChoice::System => "system",
            ThemeChoice::Light => "light",
            ThemeChoice::Dark => "dark",
        }
    }

    fn from_storage_code(code: &str) -> Option<ThemeChoice> {
        ThemeChoice::ALL
            .into_iter()
            .find(|choice| choice.storage_code() == code)
    }

    fn preference(self) -> egui::ThemePreference {
        match self {
            ThemeChoice::System => egui::ThemePreference::System,
            ThemeChoice::Light => egui::ThemePreference::Light,
            ThemeChoice::Dark => egui::ThemePreference::Dark,
        }
    }
}

/// Feedback after loading/saving a checksum file or exporting.
enum StatusMessage {
    Info(String),
    Error(String),
}

#[derive(Default)]
struct FileTab {
    slot: FileSlot,
    expected_hash_input: String,
    status: Option<StatusMessage>,
}

struct TextTab {
    input: String,
    /// The text the current `results` belong to, to avoid rehashing
    /// on every frame.
    hashed_input: String,
    results: HashResults,
    expected_hash_input: String,
}

impl Default for TextTab {
    fn default() -> Self {
        Self {
            input: String::new(),
            hashed_input: String::new(),
            results: hashing::hash_bytes(b""),
            expected_hash_input: String::new(),
        }
    }
}

#[derive(Default)]
struct CompareFilesTab {
    first: FileSlot,
    second: FileSlot,
}

pub struct HashCheckerApp {
    language: Language,
    theme: ThemeChoice,
    active_tab: Tab,
    file_tab: FileTab,
    text_tab: TextTab,
    compare_tab: CompareFilesTab,
    context_menu_enabled: bool,
    context_menu_error: Option<String>,
    settings_open: bool,
    info_open: bool,
}

impl HashCheckerApp {
    pub fn new(
        creation_context: &eframe::CreationContext<'_>,
        startup_file: Option<PathBuf>,
    ) -> Self {
        let storage = creation_context.storage;
        let language = storage
            .and_then(|storage| storage.get_string(LANGUAGE_STORAGE_KEY))
            .and_then(|code| Language::from_storage_code(&code))
            .unwrap_or_else(Language::from_system);
        let theme = storage
            .and_then(|storage| storage.get_string(THEME_STORAGE_KEY))
            .and_then(|code| ThemeChoice::from_storage_code(&code))
            .unwrap_or(ThemeChoice::System);
        creation_context.egui_ctx.set_theme(theme.preference());

        // Keep an existing context menu entry pointing at this .exe,
        // in case it was moved since the entry was created.
        let context_menu_enabled = context_menu::is_registered();
        if context_menu_enabled {
            let _ = context_menu::register(language.texts().context_menu_entry);
        }

        let mut app = Self {
            language,
            theme,
            active_tab: Tab::File,
            file_tab: FileTab::default(),
            text_tab: TextTab::default(),
            compare_tab: CompareFilesTab::default(),
            context_menu_enabled,
            context_menu_error: None,
            settings_open: false,
            info_open: false,
        };
        if let Some(path) = startup_file {
            app.select_file(path, &creation_context.egui_ctx);
        }
        app
    }

    fn texts(&self) -> &'static Texts {
        self.language.texts()
    }

    fn select_file(&mut self, path: PathBuf, ctx: &egui::Context) {
        self.file_tab.slot.select(path, ctx);
        self.file_tab.status = None;
    }

    // ------------------------------------------------------------------
    // Drag and drop
    // ------------------------------------------------------------------

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let (dropped_paths, pointer_position) = ctx.input(|input| {
            let paths: Vec<PathBuf> = input
                .raw
                .dropped_files
                .iter()
                .map(|dropped_file| dropped_file.path().to_path_buf())
                .filter(|path| path.is_file())
                .collect();
            (paths, input.pointer.latest_pos())
        });
        if dropped_paths.is_empty() {
            return;
        }

        match self.active_tab {
            Tab::File => {
                if let Some(path) = dropped_paths.into_iter().next() {
                    self.select_file(path, ctx);
                }
            }
            Tab::CompareFiles => self.handle_compare_drop(dropped_paths, pointer_position, ctx),
            // Dropping files makes no sense for text input.
            Tab::Text => {}
        }
    }

    /// Two dropped files fill both slots. A single file goes to the half of
    /// the window it was dropped on, or to the first empty slot.
    fn handle_compare_drop(
        &mut self,
        dropped_paths: Vec<PathBuf>,
        pointer_position: Option<egui::Pos2>,
        ctx: &egui::Context,
    ) {
        let mut paths = dropped_paths.into_iter();
        let (Some(first_path), second_path) = (paths.next(), paths.next()) else {
            return;
        };

        if let Some(second_path) = second_path {
            self.compare_tab.first.select(first_path, ctx);
            self.compare_tab.second.select(second_path, ctx);
            return;
        }

        let dropped_on_right_half =
            pointer_position.map(|position| position.x > ctx.content_rect().center().x);
        let use_second_slot = match dropped_on_right_half {
            Some(on_right) => on_right,
            None => {
                self.compare_tab.first.selected.is_some()
                    && self.compare_tab.second.selected.is_none()
            }
        };
        if use_second_slot {
            self.compare_tab.second.select(first_path, ctx);
        } else {
            self.compare_tab.first.select(first_path, ctx);
        }
    }

    /// Dims the window and shows a hint while a file is dragged over it.
    fn drop_overlay_ui(&self, ctx: &egui::Context) {
        let is_hovering_file = ctx.input(|input| !input.raw.hovered_files.is_empty());
        if !is_hovering_file || self.active_tab == Tab::Text {
            return;
        }
        let texts = self.texts();
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::unique("file_drop_overlay"),
        ));
        let screen_rect = ctx.content_rect();
        painter.rect_filled(screen_rect, 0.0, Color32::from_black_alpha(180));

        if self.active_tab == Tab::CompareFiles {
            let pointer_x = ctx
                .input(|input| input.pointer.latest_pos())
                .map(|pos| pos.x);
            let (left_half, right_half) = screen_rect.split_left_right_at_fraction(0.5);
            for (half, label) in [
                (left_half, texts.first_file),
                (right_half, texts.second_file),
            ] {
                let is_target = pointer_x.is_some_and(|x| half.x_range().contains(x));
                if is_target {
                    painter.rect_filled(half.shrink(12.0), 8.0, Color32::from_white_alpha(25));
                }
                painter.text(
                    half.center(),
                    egui::Align2::CENTER_CENTER,
                    label,
                    egui::FontId::proportional(24.0),
                    Color32::WHITE,
                );
            }
        } else {
            painter.text(
                screen_rect.center(),
                egui::Align2::CENTER_CENTER,
                texts.drop_overlay,
                egui::FontId::proportional(24.0),
                Color32::WHITE,
            );
        }
    }

    // ------------------------------------------------------------------
    // Top bar, settings and info
    // ------------------------------------------------------------------

    fn top_bar_ui(&mut self, ui: &mut egui::Ui) {
        let texts = self.texts();
        ui.horizontal(|ui| {
            ui.heading("AYMS Hash Checker");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(texts.info_button).clicked() {
                    self.info_open = true;
                }
                if ui.button(texts.settings_button).clicked() {
                    self.settings_open = true;
                }
            });
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.active_tab, Tab::File, texts.tab_file);
            ui.selectable_value(&mut self.active_tab, Tab::Text, texts.tab_text);
            ui.selectable_value(
                &mut self.active_tab,
                Tab::CompareFiles,
                texts.tab_compare_files,
            );
        });
    }

    fn settings_window(&mut self, ctx: &egui::Context) {
        if !self.settings_open {
            return;
        }
        let texts = self.texts();
        let mut window_open = true;
        let mut close_clicked = false;

        egui::Window::new(texts.settings_title)
            .open(&mut window_open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_width(420.0)
            .show(ctx, |ui| {
                ui.strong(texts.language_label);
                ui.horizontal(|ui| {
                    for language in Language::ALL {
                        if ui
                            .radio_value(&mut self.language, language, language.native_name())
                            .changed()
                        {
                            self.on_language_changed();
                        }
                    }
                });
                ui.add_space(8.0);

                ui.strong(texts.theme_label);
                ui.horizontal(|ui| {
                    for theme in ThemeChoice::ALL {
                        if ui
                            .radio_value(&mut self.theme, theme, theme.label(texts))
                            .changed()
                        {
                            ui.ctx().set_theme(theme.preference());
                        }
                    }
                });
                ui.add_space(8.0);

                ui.strong(texts.context_menu_label);
                let mut enabled = self.context_menu_enabled;
                if ui
                    .checkbox(&mut enabled, texts.context_menu_checkbox)
                    .changed()
                {
                    self.set_context_menu(enabled);
                }
                ui.add(egui::Label::new(RichText::new(texts.context_menu_note).weak()).wrap());
                if let Some(error) = &self.context_menu_error {
                    ui.colored_label(ui.visuals().error_fg_color, error);
                }

                ui.add_space(8.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(texts.close_button).clicked() {
                        close_clicked = true;
                    }
                });
            });

        self.settings_open = window_open && !close_clicked;
    }

    fn on_language_changed(&mut self) {
        // The menu entry text follows the interface language.
        if self.context_menu_enabled {
            self.set_context_menu(true);
        }
    }

    fn set_context_menu(&mut self, enabled: bool) {
        let result = if enabled {
            context_menu::register(self.texts().context_menu_entry)
        } else {
            context_menu::unregister()
        };
        match result {
            Ok(()) => {
                self.context_menu_enabled = enabled;
                self.context_menu_error = None;
            }
            Err(error) => {
                self.context_menu_enabled = context_menu::is_registered();
                self.context_menu_error =
                    Some(format!("{}: {error}", self.texts().context_menu_error));
            }
        }
    }

    fn info_window(&mut self, ctx: &egui::Context) {
        if !self.info_open {
            return;
        }
        let texts = self.texts();
        let mut window_open = true;
        let mut close_clicked = false;

        egui::Window::new(texts.info_title)
            .open(&mut window_open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.heading("AYMS Hash Checker");
                    ui.label(format!(
                        "{} {}",
                        texts.info_version,
                        env!("CARGO_PKG_VERSION")
                    ));
                    ui.add_space(6.0);
                    ui.label(texts.info_description);
                    ui.add_space(6.0);
                    ui.label("© 2026 AYMS Digital");
                    ui.weak(texts.info_license);
                    ui.add_space(6.0);
                    ui.hyperlink_to(texts.info_repository, REPOSITORY_URL);
                    ui.add_space(8.0);
                    if ui.button(texts.close_button).clicked() {
                        close_clicked = true;
                    }
                });
            });

        self.info_open = window_open && !close_clicked;
    }

    // ------------------------------------------------------------------
    // File tab
    // ------------------------------------------------------------------

    fn file_tab_ui(&mut self, ui: &mut egui::Ui) {
        let texts = self.texts();
        ui.strong(texts.file_section);
        ui.add_space(4.0);

        let mut chosen_path = None;
        ui.horizontal(|ui| {
            if ui.button(texts.choose_file_button).clicked() {
                chosen_path = rfd::FileDialog::new().pick_file();
            }
            if self.file_tab.slot.job.is_running() && ui.button(texts.cancel_button).clicked() {
                self.file_tab.slot.job.cancel();
            }
        });
        if let Some(path) = chosen_path {
            self.select_file(path, ui.ctx());
        }
        ui.add_space(4.0);
        file_slot_details_ui(ui, &self.file_tab.slot, texts, Some(texts.drop_hint));

        ui.add_space(10.0);
        ui.separator();
        self.file_compare_section_ui(ui);

        ui.add_space(10.0);
        ui.separator();
        self.file_results_section_ui(ui);
    }

    fn file_compare_section_ui(&mut self, ui: &mut egui::Ui) {
        let texts = self.texts();
        ui.strong(texts.compare_section);
        ui.add_space(4.0);
        expected_hash_input_ui(ui, &mut self.file_tab.expected_hash_input, texts);

        let has_file = self.file_tab.slot.selected.is_some();
        ui.add_space(4.0);
        if ui
            .add_enabled(has_file, egui::Button::new(texts.load_checksum_button))
            .clicked()
        {
            self.load_checksum_file();
        }
        ui.add_space(4.0);

        match self.file_tab.slot.job.results() {
            Some(results) => {
                let outcome = hashing::compare_hash(&self.file_tab.expected_hash_input, results);
                compare_outcome_ui(ui, &outcome, texts);
            }
            None if !self.file_tab.expected_hash_input.trim().is_empty() => {
                ui.weak(texts.compare_waiting);
            }
            None => {}
        }
    }

    fn file_results_section_ui(&mut self, ui: &mut egui::Ui) {
        let texts = self.texts();
        let ctx = ui.ctx().clone();

        ui.horizontal(|ui| {
            ui.strong(texts.results_section);
            let has_results = self.file_tab.slot.job.results().is_some();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add_enabled(has_results, egui::Button::new(texts.save_checksum_button))
                    .clicked()
                {
                    self.save_checksum_file();
                }
                if ui
                    .add_enabled(has_results, egui::Button::new(texts.export_button))
                    .clicked()
                {
                    self.export_results();
                }
                if ui
                    .add_enabled(has_results, egui::Button::new(texts.copy_all_button))
                    .clicked()
                    && let Some(export) = self.export_data()
                {
                    ctx.copy_text(export);
                }
            });
        });

        match &self.file_tab.status {
            Some(StatusMessage::Info(message)) => {
                ui.colored_label(MATCH_COLOR, message);
            }
            Some(StatusMessage::Error(message)) => {
                ui.colored_label(ui.visuals().error_fg_color, message);
            }
            None => {}
        }
        ui.add_space(4.0);

        match self.file_tab.slot.job.results() {
            Some(results) => {
                let outcome = hashing::compare_hash(&self.file_tab.expected_hash_input, results);
                hash_list_ui(ui, results, &outcome, texts);
            }
            None => {
                ui.weak(texts.results_placeholder);
            }
        }
    }

    /// Text used for "Copy all".
    fn export_data(&self) -> Option<String> {
        let selected = self.file_tab.slot.selected.as_ref()?;
        let results = self.file_tab.slot.job.results()?;
        let file_name = selected.file_name();
        let file_path = selected.path.display().to_string();
        let export = ExportData {
            file_name: &file_name,
            file_path: &file_path,
            size_bytes: selected.size_bytes,
            results,
        };
        Some(export.to_text(self.texts()))
    }

    fn export_results(&mut self) {
        let texts = self.texts();
        let (Some(selected), Some(results)) = (
            self.file_tab.slot.selected.as_ref(),
            self.file_tab.slot.job.results(),
        ) else {
            return;
        };
        let file_name = selected.file_name();
        let Some(target) = rfd::FileDialog::new()
            .set_file_name(format!("{file_name}.hashes.txt"))
            .add_filter(texts.export_filter_text, &["txt"])
            .add_filter(texts.export_filter_json, &["json"])
            .save_file()
        else {
            return;
        };

        let file_path = selected.path.display().to_string();
        let export = ExportData {
            file_name: &file_name,
            file_path: &file_path,
            size_bytes: selected.size_bytes,
            results,
        };
        let is_json = target
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("json"));
        let content = if is_json {
            export.to_json()
        } else {
            export.to_text(texts)
        };

        self.file_tab.status = Some(match std::fs::write(&target, content) {
            Ok(()) => {
                StatusMessage::Info(format!("{}: {}", texts.export_success, target.display()))
            }
            Err(error) => StatusMessage::Error(format!("{}: {error}", texts.export_error)),
        });
    }

    fn save_checksum_file(&mut self) {
        let texts = self.texts();
        let (Some(selected), Some(results)) = (
            self.file_tab.slot.selected.as_ref(),
            self.file_tab.slot.job.results(),
        ) else {
            return;
        };
        let file_name = selected.file_name();

        let mut dialog = rfd::FileDialog::new().set_file_name(format!(
            "{file_name}.{}",
            Algorithm::Sha256.checksum_extension()
        ));
        if let Some(directory) = selected.path.parent() {
            dialog = dialog.set_directory(directory);
        }
        for algorithm in Algorithm::ALL {
            dialog = dialog.add_filter(algorithm.display_name(), &[algorithm.checksum_extension()]);
        }
        let Some(target) = dialog.save_file() else {
            return;
        };

        let algorithm = target
            .extension()
            .and_then(|extension| Algorithm::from_checksum_extension(&extension.to_string_lossy()));
        let Some(algorithm) = algorithm else {
            self.file_tab.status = Some(StatusMessage::Error(
                texts.checksum_unknown_extension.to_owned(),
            ));
            return;
        };

        let content = checksum_file_content(algorithm, results.get(algorithm), &file_name);
        self.file_tab.status = Some(match std::fs::write(&target, content) {
            Ok(()) => StatusMessage::Info(format!(
                "{} ({algorithm}): {}",
                texts.checksum_saved,
                target.display()
            )),
            Err(error) => StatusMessage::Error(format!("{}: {error}", texts.checksum_save_error)),
        });
    }

    fn load_checksum_file(&mut self) {
        let texts = self.texts();
        let Some(selected) = self.file_tab.slot.selected.as_ref() else {
            return;
        };
        let extensions: Vec<&str> = Algorithm::ALL
            .into_iter()
            .map(Algorithm::checksum_extension)
            .chain(["txt"])
            .collect();
        let mut dialog = rfd::FileDialog::new()
            .add_filter(texts.checksum_filter_name, &extensions)
            .add_filter(texts.all_files_filter, &["*"]);
        if let Some(directory) = selected.path.parent() {
            dialog = dialog.set_directory(directory);
        }
        let Some(checksum_path) = dialog.pick_file() else {
            return;
        };

        let checksum_file_name = checksum_path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let content = match std::fs::read(&checksum_path) {
            Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
            Err(error) => {
                self.file_tab.status = Some(StatusMessage::Error(format!(
                    "{}: {error}",
                    texts.checksum_read_error
                )));
                return;
            }
        };

        let extension = checksum_path
            .extension()
            .map(|extension| extension.to_string_lossy().into_owned());
        let entries = parse_checksum_file(&content, extension.as_deref());
        match find_entry_for_file(&entries, &selected.file_name()) {
            Some(entry) => {
                self.file_tab.expected_hash_input = entry.hash.clone();
                self.file_tab.status = Some(StatusMessage::Info(format!(
                    "{}: {checksum_file_name}",
                    texts.checksum_loaded
                )));
            }
            None => {
                self.file_tab.status = Some(StatusMessage::Error(format!(
                    "{}: {checksum_file_name}",
                    texts.checksum_no_entry
                )));
            }
        }
    }

    // ------------------------------------------------------------------
    // Text tab
    // ------------------------------------------------------------------

    fn text_tab_ui(&mut self, ui: &mut egui::Ui) {
        let texts = self.texts();
        let tab = &mut self.text_tab;

        ui.strong(texts.text_section);
        ui.add_space(4.0);
        ui.add(
            egui::TextEdit::multiline(&mut tab.input)
                .hint_text(texts.text_hint)
                .desired_rows(5)
                .desired_width(f32::INFINITY),
        );
        ui.weak(texts.text_encoding_note);

        if tab.input != tab.hashed_input {
            tab.results = hashing::hash_bytes(tab.input.as_bytes());
            tab.hashed_input = tab.input.clone();
        }

        ui.add_space(10.0);
        ui.separator();
        ui.strong(texts.compare_section);
        ui.add_space(4.0);
        expected_hash_input_ui(ui, &mut tab.expected_hash_input, texts);
        ui.add_space(4.0);
        let outcome = hashing::compare_hash(&tab.expected_hash_input, &tab.results);
        compare_outcome_ui(ui, &outcome, texts);

        ui.add_space(10.0);
        ui.separator();
        ui.strong(texts.results_section);
        ui.add_space(4.0);
        hash_list_ui(ui, &tab.results, &outcome, texts);
    }

    // ------------------------------------------------------------------
    // Compare files tab
    // ------------------------------------------------------------------

    fn compare_files_tab_ui(&mut self, ui: &mut egui::Ui) {
        let texts = self.texts();
        ui.label(texts.compare_files_intro);
        ui.add_space(8.0);

        let ctx = ui.ctx().clone();
        ui.columns(2, |columns| {
            compare_slot_ui(
                &mut columns[0],
                &mut self.compare_tab.first,
                texts.first_file,
                texts,
                &ctx,
            );
            compare_slot_ui(
                &mut columns[1],
                &mut self.compare_tab.second,
                texts.second_file,
                texts,
                &ctx,
            );
        });

        let (Some(first), Some(second)) = (
            self.compare_tab.first.job.results(),
            self.compare_tab.second.job.results(),
        ) else {
            return;
        };

        ui.add_space(10.0);
        ui.separator();
        ui.add_space(4.0);
        let identical = first.get(Algorithm::Sha256) == second.get(Algorithm::Sha256);
        if identical {
            ui.colored_label(
                MATCH_COLOR,
                RichText::new(format!("✔ {}", texts.files_identical))
                    .strong()
                    .size(16.0),
            );
        } else {
            ui.colored_label(
                ui.visuals().error_fg_color,
                RichText::new(format!("✖ {}", texts.files_different))
                    .strong()
                    .size(16.0),
            );
        }
        ui.weak(texts.compare_files_basis);
    }

    fn poll_jobs(&mut self) {
        self.file_tab.slot.job.poll();
        self.compare_tab.first.job.poll();
        self.compare_tab.second.job.poll();
    }

    fn any_job_running(&self) -> bool {
        self.file_tab.slot.job.is_running()
            || self.compare_tab.first.job.is_running()
            || self.compare_tab.second.job.is_running()
    }
}

// ----------------------------------------------------------------------
// Widgets shared by several tabs
// ----------------------------------------------------------------------

/// Path, size and progress/error of a file slot.
fn file_slot_details_ui(
    ui: &mut egui::Ui,
    slot: &FileSlot,
    texts: &Texts,
    empty_hint: Option<&str>,
) {
    match &slot.selected {
        Some(selected) => {
            ui.add(egui::Label::new(selected.path.display().to_string()).wrap());
            if let Some(size_bytes) = selected.size_bytes {
                ui.weak(format!(
                    "{}: {}",
                    texts.file_size_label,
                    format_file_size(size_bytes)
                ));
            }
        }
        None => {
            ui.weak(texts.no_file_selected);
            if let Some(hint) = empty_hint {
                ui.weak(hint);
            }
        }
    }

    match &slot.job {
        JobState::Running(job) => {
            ui.add_space(6.0);
            ui.add(
                egui::ProgressBar::new(job.progress())
                    .show_percentage()
                    .text(texts.calculating),
            );
            let elapsed = job.elapsed();
            let mut details = Vec::new();
            if let Some(speed) = bytes_per_second(job.processed_bytes(), elapsed) {
                details.push(format!("{}/s", format_file_size(speed)));
            }
            if let Some(remaining) =
                estimate_remaining(job.processed_bytes(), job.total_bytes(), elapsed)
            {
                details.push(format!(
                    "{} {}",
                    format_duration(remaining),
                    texts.remaining_label
                ));
            }
            if !details.is_empty() {
                ui.weak(details.join("  ·  "));
            }
        }
        JobState::Cancelled => {
            ui.add_space(6.0);
            ui.colored_label(ui.visuals().warn_fg_color, texts.cancelled);
        }
        JobState::Failed(error_message) => {
            ui.add_space(6.0);
            let message = if error_message.is_empty() {
                format!("{}.", texts.read_error)
            } else {
                format!("{}: {error_message}", texts.read_error)
            };
            ui.colored_label(ui.visuals().error_fg_color, message);
        }
        JobState::Idle | JobState::Finished(_) => {}
    }
}

fn expected_hash_input_ui(ui: &mut egui::Ui, input: &mut String, texts: &Texts) {
    ui.add(
        egui::TextEdit::singleline(input)
            .hint_text(texts.compare_hint)
            .font(egui::TextStyle::Monospace)
            .desired_width(f32::INFINITY),
    );
}

fn algorithm_list(algorithms: &[Algorithm]) -> String {
    algorithms
        .iter()
        .map(|algorithm| algorithm.display_name())
        .collect::<Vec<_>>()
        .join(" / ")
}

fn compare_outcome_ui(ui: &mut egui::Ui, outcome: &CompareOutcome, texts: &Texts) {
    match outcome {
        CompareOutcome::Empty => {}
        CompareOutcome::InvalidFormat => {
            ui.colored_label(ui.visuals().warn_fg_color, texts.compare_invalid);
        }
        CompareOutcome::Match(algorithm) => {
            ui.colored_label(
                MATCH_COLOR,
                RichText::new(format!("✔ {} ({algorithm})", texts.compare_match)).strong(),
            );
        }
        CompareOutcome::Mismatch(algorithms) => {
            ui.colored_label(
                ui.visuals().error_fg_color,
                RichText::new(format!(
                    "✖ {} ({})",
                    texts.compare_mismatch,
                    algorithm_list(algorithms)
                ))
                .strong(),
            );
        }
    }
}

/// One framed row per algorithm with name, copy button and hash.
fn hash_list_ui(ui: &mut egui::Ui, results: &HashResults, outcome: &CompareOutcome, texts: &Texts) {
    for (algorithm, hash) in results.iter() {
        let stroke = match outcome {
            CompareOutcome::Match(matched) if *matched == algorithm => {
                Stroke::new(2.0, MATCH_COLOR)
            }
            // Only highlight a mismatch when the algorithm is unambiguous.
            CompareOutcome::Mismatch(candidates) if candidates.as_slice() == [algorithm] => {
                Stroke::new(2.0, ui.visuals().error_fg_color)
            }
            _ => ui.visuals().widgets.noninteractive.bg_stroke,
        };

        egui::Frame::group(ui.style())
            .stroke(stroke)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.strong(algorithm.display_name());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .small_button(texts.copy_button)
                            .on_hover_text(texts.copy_tooltip)
                            .clicked()
                        {
                            ui.ctx().copy_text(hash.to_owned());
                        }
                    });
                });
                ui.add(
                    egui::Label::new(RichText::new(hash).monospace())
                        .wrap()
                        .selectable(true),
                );
            });
        ui.add_space(4.0);
    }
}

/// One side of the "Compare files" tab.
fn compare_slot_ui(
    ui: &mut egui::Ui,
    slot: &mut FileSlot,
    title: &str,
    texts: &Texts,
    ctx: &egui::Context,
) {
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.strong(title);
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if ui.button(texts.choose_file_button).clicked()
                && let Some(path) = rfd::FileDialog::new().pick_file()
            {
                slot.select(path, ctx);
            }
            if slot.job.is_running() && ui.button(texts.cancel_button).clicked() {
                slot.job.cancel();
            }
        });
        ui.add_space(4.0);
        file_slot_details_ui(ui, slot, texts, None);

        if let Some(results) = slot.job.results() {
            ui.add_space(6.0);
            ui.weak(Algorithm::Sha256.display_name());
            ui.add(
                egui::Label::new(RichText::new(results.get(Algorithm::Sha256)).monospace())
                    .wrap()
                    .selectable(true),
            );
        }
    });
}

impl eframe::App for HashCheckerApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_jobs();
        self.handle_dropped_files(ctx);
        if self.any_job_running() {
            ctx.request_repaint_after(PROGRESS_REPAINT_INTERVAL);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::top("top_bar").show(ui, |ui| {
            ui.add_space(6.0);
            self.top_bar_ui(ui);
            ui.add_space(6.0);
        });

        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| match self.active_tab {
                    Tab::File => self.file_tab_ui(ui),
                    Tab::Text => self.text_tab_ui(ui),
                    Tab::CompareFiles => self.compare_files_tab_ui(ui),
                });
        });

        let ctx = ui.ctx().clone();
        self.settings_window(&ctx);
        self.info_window(&ctx);
        self.drop_overlay_ui(&ctx);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        storage.set_string(
            LANGUAGE_STORAGE_KEY,
            self.language.storage_code().to_owned(),
        );
        storage.set_string(THEME_STORAGE_KEY, self.theme.storage_code().to_owned());
    }
}
