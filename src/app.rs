//! The egui user interface of AYMS Hash Checker.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;
use std::time::Duration;

use eframe::egui::{self, Color32, RichText, Stroke};

use ayms_hash_checker::hashing::{
    self, Algorithm, CompareOutcome, HashError, HashResults, format_file_size,
};
use ayms_hash_checker::i18n::{Language, Texts};

/// How often the window repaints while a calculation is running,
/// so the progress bar moves smoothly without wasting CPU time.
const PROGRESS_REPAINT_INTERVAL: Duration = Duration::from_millis(50);

/// Colour used for a successful hash comparison.
const MATCH_COLOR: Color32 = Color32::from_rgb(46, 160, 67);

/// A hash calculation running on a background thread.
struct RunningJob {
    total_bytes: u64,
    processed_bytes: Arc<AtomicU64>,
    cancel_requested: Arc<AtomicBool>,
    result_receiver: Receiver<Result<HashResults, HashError>>,
}

impl RunningJob {
    /// Fraction between 0.0 and 1.0 for the progress bar.
    fn progress(&self) -> f32 {
        if self.total_bytes == 0 {
            return 0.0;
        }
        let processed = self.processed_bytes.load(Ordering::Relaxed);
        (processed as f64 / self.total_bytes as f64).clamp(0.0, 1.0) as f32
    }
}

/// State of the hash calculation for the selected file.
enum JobState {
    /// No file has been selected yet.
    Idle,
    Running(RunningJob),
    Finished(HashResults),
    Failed(String),
    Cancelled,
}

/// The selected file and its size, shown in the file section.
struct SelectedFile {
    path: PathBuf,
    size_bytes: Option<u64>,
}

pub struct HashCheckerApp {
    language: Language,
    selected_file: Option<SelectedFile>,
    job: JobState,
    expected_hash_input: String,
}

impl HashCheckerApp {
    pub fn new(_creation_context: &eframe::CreationContext<'_>) -> Self {
        Self {
            language: Language::from_system(),
            selected_file: None,
            job: JobState::Idle,
            expected_hash_input: String::new(),
        }
    }

    fn texts(&self) -> &'static Texts {
        self.language.texts()
    }

    /// Selects `path` and starts calculating its hashes in the background.
    /// A calculation that is still running for a previous file is cancelled.
    fn start_hashing(&mut self, path: PathBuf, ctx: &egui::Context) {
        self.cancel_running_job();

        let size_bytes = std::fs::metadata(&path).ok().map(|metadata| metadata.len());
        self.selected_file = Some(SelectedFile {
            path: path.clone(),
            size_bytes,
        });

        let processed_bytes = Arc::new(AtomicU64::new(0));
        let cancel_requested = Arc::new(AtomicBool::new(false));
        let (result_sender, result_receiver) = mpsc::channel();

        let thread_processed_bytes = Arc::clone(&processed_bytes);
        let thread_cancel_requested = Arc::clone(&cancel_requested);
        let repaint_context = ctx.clone();
        thread::spawn(move || {
            let result =
                hashing::hash_file(&path, &thread_processed_bytes, &thread_cancel_requested);
            // The receiver is gone if another file was selected in the
            // meantime; the result is no longer needed then.
            let _ = result_sender.send(result);
            repaint_context.request_repaint();
        });

        self.job = JobState::Running(RunningJob {
            total_bytes: size_bytes.unwrap_or(0),
            processed_bytes,
            cancel_requested,
            result_receiver,
        });
    }

    fn cancel_running_job(&mut self) {
        if let JobState::Running(job) = &self.job {
            job.cancel_requested.store(true, Ordering::Relaxed);
        }
    }

    /// Moves a finished background calculation into the job state.
    fn poll_running_job(&mut self) {
        let JobState::Running(job) = &self.job else {
            return;
        };
        let next_state = match job.result_receiver.try_recv() {
            Ok(Ok(results)) => JobState::Finished(results),
            Ok(Err(HashError::Cancelled)) => JobState::Cancelled,
            Ok(Err(HashError::Io(error))) => JobState::Failed(error.to_string()),
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => JobState::Failed(String::new()),
        };
        self.job = next_state;
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped_path = ctx.input(|input| {
            input
                .raw
                .dropped_files
                .iter()
                .map(|dropped_file| dropped_file.path().to_path_buf())
                .find(|path| path.is_file())
        });
        if let Some(path) = dropped_path {
            self.start_hashing(path, ctx);
        }
    }

    fn top_bar_ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading("AYMS Hash Checker");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // Right-to-left layout: add the buttons in reverse order.
                for language in Language::ALL.into_iter().rev() {
                    ui.selectable_value(&mut self.language, language, language.short_label());
                }
                ui.label(self.texts().language_label);
            });
        });
    }

    fn file_section_ui(&mut self, ui: &mut egui::Ui) {
        let texts = self.texts();
        ui.strong(texts.file_section);
        ui.add_space(4.0);

        let mut chosen_path = None;
        ui.horizontal(|ui| {
            let is_running = matches!(self.job, JobState::Running(_));
            if ui.button(texts.choose_file_button).clicked() {
                chosen_path = rfd::FileDialog::new().pick_file();
            }
            if is_running && ui.button(texts.cancel_button).clicked() {
                self.cancel_running_job();
            }
        });
        if let Some(path) = chosen_path {
            self.start_hashing(path, ui.ctx());
        }

        ui.add_space(4.0);
        match &self.selected_file {
            Some(selected_file) => {
                ui.add(egui::Label::new(selected_file.path.display().to_string()).wrap());
                if let Some(size_bytes) = selected_file.size_bytes {
                    ui.weak(format!(
                        "{}: {}",
                        texts.file_size_label,
                        format_file_size(size_bytes)
                    ));
                }
            }
            None => {
                ui.weak(texts.no_file_selected);
                ui.weak(texts.drop_hint);
            }
        }

        match &self.job {
            JobState::Running(job) => {
                ui.add_space(6.0);
                ui.add(
                    egui::ProgressBar::new(job.progress())
                        .show_percentage()
                        .text(texts.calculating),
                );
                ui.ctx().request_repaint_after(PROGRESS_REPAINT_INTERVAL);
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

    fn results_section_ui(&self, ui: &mut egui::Ui, compare_outcome: CompareOutcome) {
        let texts = self.texts();
        ui.strong(texts.results_section);
        ui.add_space(4.0);

        let JobState::Finished(results) = &self.job else {
            ui.weak(texts.results_placeholder);
            return;
        };

        for algorithm in Algorithm::ALL {
            let hash = results.get(algorithm);
            let stroke = match compare_outcome {
                CompareOutcome::Match(matched) if matched == algorithm => {
                    Stroke::new(2.0, MATCH_COLOR)
                }
                CompareOutcome::Mismatch(mismatched) if mismatched == algorithm => {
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

    fn compare_section_ui(&mut self, ui: &mut egui::Ui, compare_outcome: CompareOutcome) {
        let texts = self.texts();
        ui.strong(texts.compare_section);
        ui.add_space(4.0);

        ui.add(
            egui::TextEdit::singleline(&mut self.expected_hash_input)
                .hint_text(texts.compare_hint)
                .font(egui::TextStyle::Monospace)
                .desired_width(f32::INFINITY),
        );
        ui.add_space(4.0);

        if !matches!(self.job, JobState::Finished(_)) {
            if !self.expected_hash_input.trim().is_empty() {
                ui.weak(texts.compare_waiting);
            }
            return;
        }

        match compare_outcome {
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
            CompareOutcome::Mismatch(algorithm) => {
                ui.colored_label(
                    ui.visuals().error_fg_color,
                    RichText::new(format!("✖ {} ({algorithm})", texts.compare_mismatch)).strong(),
                );
            }
        }
    }

    /// Dims the window and shows a hint while a file is dragged over it.
    fn drop_overlay_ui(&self, ctx: &egui::Context) {
        let is_hovering_file = ctx.input(|input| !input.raw.hovered_files.is_empty());
        if !is_hovering_file {
            return;
        }
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::unique("file_drop_overlay"),
        ));
        let screen_rect = ctx.content_rect();
        painter.rect_filled(screen_rect, 0.0, Color32::from_black_alpha(180));
        painter.text(
            screen_rect.center(),
            egui::Align2::CENTER_CENTER,
            self.texts().drop_overlay,
            egui::FontId::proportional(24.0),
            Color32::WHITE,
        );
    }

    fn current_compare_outcome(&self) -> CompareOutcome {
        match &self.job {
            JobState::Finished(results) => {
                hashing::compare_hash(&self.expected_hash_input, results)
            }
            _ => CompareOutcome::Empty,
        }
    }
}

impl eframe::App for HashCheckerApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_running_job();
        self.handle_dropped_files(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::top("top_bar").show(ui, |ui| {
            ui.add_space(6.0);
            self.top_bar_ui(ui);
            ui.add_space(6.0);
        });

        let compare_outcome = self.current_compare_outcome();
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                self.file_section_ui(ui);
                ui.add_space(10.0);
                ui.separator();
                self.compare_section_ui(ui, compare_outcome);
                ui.add_space(10.0);
                ui.separator();
                self.results_section_ui(ui, compare_outcome);
            });
        });

        self.drop_overlay_ui(ui.ctx());
    }
}

impl Drop for HashCheckerApp {
    fn drop(&mut self) {
        // Stop a running calculation when the window is closed.
        self.cancel_running_job();
    }
}
