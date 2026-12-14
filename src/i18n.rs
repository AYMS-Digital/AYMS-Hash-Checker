//! User interface texts in German and English.

/// Languages the user interface can be switched to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    German,
    English,
}

impl Language {
    /// All languages in the order they appear in the settings.
    pub const ALL: [Language; 2] = [Language::German, Language::English];

    /// Name of the language in that language.
    pub fn native_name(self) -> &'static str {
        match self {
            Language::German => "Deutsch",
            Language::English => "English",
        }
    }

    /// Short code used to store the language in the settings file.
    pub fn storage_code(self) -> &'static str {
        match self {
            Language::German => "de",
            Language::English => "en",
        }
    }

    /// Reads a language stored with [`Language::storage_code`].
    pub fn from_storage_code(code: &str) -> Option<Language> {
        Language::ALL
            .into_iter()
            .find(|language| language.storage_code() == code)
    }

    /// Starts in German if the Windows display language is German,
    /// otherwise in English.
    pub fn from_system() -> Language {
        Self::from_locale(sys_locale::get_locale().as_deref())
    }

    /// Maps a BCP 47 locale such as `de-CH` or `en-US` to a language.
    pub fn from_locale(locale: Option<&str>) -> Language {
        match locale {
            Some(tag) if tag.to_ascii_lowercase().starts_with("de") => Language::German,
            _ => Language::English,
        }
    }

    /// Returns all user interface texts for this language.
    pub fn texts(self) -> &'static Texts {
        match self {
            Language::German => &GERMAN,
            Language::English => &ENGLISH,
        }
    }
}

/// All texts shown in the user interface.
pub struct Texts {
    // Top bar and tabs
    pub settings_button: &'static str,
    pub info_button: &'static str,
    pub tab_file: &'static str,
    pub tab_text: &'static str,
    pub tab_compare_files: &'static str,

    // File selection and progress
    pub file_section: &'static str,
    pub choose_file_button: &'static str,
    pub no_file_selected: &'static str,
    pub drop_hint: &'static str,
    pub drop_overlay: &'static str,
    pub file_size_label: &'static str,
    pub calculating: &'static str,
    pub remaining_label: &'static str,
    pub cancel_button: &'static str,
    pub cancelled: &'static str,
    pub read_error: &'static str,

    // Results
    pub results_section: &'static str,
    pub results_placeholder: &'static str,
    pub copy_button: &'static str,
    pub copy_tooltip: &'static str,
    pub copy_all_button: &'static str,
    pub export_button: &'static str,
    pub export_filter_text: &'static str,
    pub export_filter_json: &'static str,
    pub export_success: &'static str,
    pub export_error: &'static str,

    // Checksum files
    pub load_checksum_button: &'static str,
    pub save_checksum_button: &'static str,
    pub checksum_filter_name: &'static str,
    pub all_files_filter: &'static str,
    pub checksum_loaded: &'static str,
    pub checksum_no_entry: &'static str,
    pub checksum_read_error: &'static str,
    pub checksum_saved: &'static str,
    pub checksum_save_error: &'static str,
    pub checksum_unknown_extension: &'static str,

    // Compare with expected hash
    pub compare_section: &'static str,
    pub compare_hint: &'static str,
    pub compare_waiting: &'static str,
    pub compare_match: &'static str,
    pub compare_mismatch: &'static str,
    pub compare_invalid: &'static str,

    // Text tab
    pub text_section: &'static str,
    pub text_hint: &'static str,
    pub text_encoding_note: &'static str,

    // Compare files tab
    pub compare_files_intro: &'static str,
    pub first_file: &'static str,
    pub second_file: &'static str,
    pub files_identical: &'static str,
    pub files_different: &'static str,
    pub compare_files_basis: &'static str,

    // Export labels
    pub export_file_label: &'static str,
    pub export_path_label: &'static str,
    pub export_size_label: &'static str,
    pub bytes_unit: &'static str,

    // Settings window
    pub settings_title: &'static str,
    pub language_label: &'static str,
    pub theme_label: &'static str,
    pub theme_system: &'static str,
    pub theme_light: &'static str,
    pub theme_dark: &'static str,
    pub context_menu_label: &'static str,
    pub context_menu_checkbox: &'static str,
    pub context_menu_note: &'static str,
    pub context_menu_entry: &'static str,
    pub context_menu_error: &'static str,

    // Info window
    pub info_title: &'static str,
    pub info_version: &'static str,
    pub info_description: &'static str,
    pub info_license: &'static str,
    pub info_repository: &'static str,
    pub close_button: &'static str,
}

static GERMAN: Texts = Texts {
    settings_button: "Einstellungen",
    info_button: "Info",
    tab_file: "Datei",
    tab_text: "Text",
    tab_compare_files: "Dateien vergleichen",

    file_section: "Datei",
    choose_file_button: "Datei auswählen …",
    no_file_selected: "Keine Datei ausgewählt.",
    drop_hint: "Datei auswählen oder ins Fenster ziehen.",
    drop_overlay: "Datei hier ablegen",
    file_size_label: "Grösse",
    calculating: "Berechne Hashes …",
    remaining_label: "verbleibend",
    cancel_button: "Abbrechen",
    cancelled: "Berechnung abgebrochen.",
    read_error: "Die Datei konnte nicht gelesen werden",

    results_section: "Hashes",
    results_placeholder: "Noch keine Hashes berechnet.",
    copy_button: "Kopieren",
    copy_tooltip: "Hash in die Zwischenablage kopieren",
    copy_all_button: "Alle kopieren",
    export_button: "Exportieren …",
    export_filter_text: "Textdatei",
    export_filter_json: "JSON",
    export_success: "Exportiert nach",
    export_error: "Export fehlgeschlagen",

    load_checksum_button: "Prüfsummendatei laden …",
    save_checksum_button: "Prüfsummendatei speichern …",
    checksum_filter_name: "Prüfsummendateien",
    all_files_filter: "Alle Dateien",
    checksum_loaded: "Hash geladen aus",
    checksum_no_entry: "Kein passender Eintrag für diese Datei gefunden in",
    checksum_read_error: "Die Prüfsummendatei konnte nicht gelesen werden",
    checksum_saved: "Gespeichert",
    checksum_save_error: "Speichern fehlgeschlagen",
    checksum_unknown_extension: "Unbekannte Dateiendung. Möglich sind: .sha256, .md5, .sha1, .sha512, .sfv, .sha384, .sha3-256, .b3",

    compare_section: "Vergleichen",
    compare_hint: "Erwarteten Hash hier einfügen",
    compare_waiting: "Der Vergleich ist möglich, sobald die Hashes berechnet sind.",
    compare_match: "Übereinstimmung",
    compare_mismatch: "Keine Übereinstimmung",
    compare_invalid: "Kein gültiger Hash (erwartet werden 8, 32, 40, 64, 96 oder 128 Hex-Zeichen).",

    text_section: "Text",
    text_hint: "Text eingeben oder einfügen …",
    text_encoding_note: "Der Text wird als UTF-8 gehasht.",

    compare_files_intro: "Wähle zwei Dateien aus oder ziehe sie ins Fenster.",
    first_file: "Datei 1",
    second_file: "Datei 2",
    files_identical: "Die Dateien sind identisch.",
    files_different: "Die Dateien sind unterschiedlich.",
    compare_files_basis: "Verglichen über SHA-256.",

    export_file_label: "Datei",
    export_path_label: "Pfad",
    export_size_label: "Grösse",
    bytes_unit: "Bytes",

    settings_title: "Einstellungen",
    language_label: "Sprache",
    theme_label: "Darstellung",
    theme_system: "Wie Windows",
    theme_light: "Hell",
    theme_dark: "Dunkel",
    context_menu_label: "Explorer-Kontextmenü",
    context_menu_checkbox: "Eintrag im Rechtsklickmenü von Dateien anzeigen",
    context_menu_note: "Unter Windows 11 erscheint der Eintrag unter «Weitere Optionen anzeigen». Wird die .exe verschoben, wird der Eintrag beim nächsten Start automatisch angepasst.",
    context_menu_entry: "Mit AYMS Hash Checker prüfen",
    context_menu_error: "Das Kontextmenü konnte nicht geändert werden",

    info_title: "Info",
    info_version: "Version",
    info_description: "Berechnet und prüft Hashes von Dateien und Text.",
    info_license: "Lizenz: MIT oder Apache-2.0",
    info_repository: "Quellcode auf GitHub",
    close_button: "Schliessen",
};

static ENGLISH: Texts = Texts {
    settings_button: "Settings",
    info_button: "About",
    tab_file: "File",
    tab_text: "Text",
    tab_compare_files: "Compare files",

    file_section: "File",
    choose_file_button: "Choose file …",
    no_file_selected: "No file selected.",
    drop_hint: "Choose a file or drag it into the window.",
    drop_overlay: "Drop file here",
    file_size_label: "Size",
    calculating: "Calculating hashes …",
    remaining_label: "remaining",
    cancel_button: "Cancel",
    cancelled: "Calculation cancelled.",
    read_error: "The file could not be read",

    results_section: "Hashes",
    results_placeholder: "No hashes calculated yet.",
    copy_button: "Copy",
    copy_tooltip: "Copy hash to clipboard",
    copy_all_button: "Copy all",
    export_button: "Export …",
    export_filter_text: "Text file",
    export_filter_json: "JSON",
    export_success: "Exported to",
    export_error: "Export failed",

    load_checksum_button: "Load checksum file …",
    save_checksum_button: "Save checksum file …",
    checksum_filter_name: "Checksum files",
    all_files_filter: "All files",
    checksum_loaded: "Hash loaded from",
    checksum_no_entry: "No matching entry for this file found in",
    checksum_read_error: "The checksum file could not be read",
    checksum_saved: "Saved",
    checksum_save_error: "Saving failed",
    checksum_unknown_extension: "Unknown file extension. Supported: .sha256, .md5, .sha1, .sha512, .sfv, .sha384, .sha3-256, .b3",

    compare_section: "Compare",
    compare_hint: "Paste the expected hash here",
    compare_waiting: "Comparison is available once the hashes are calculated.",
    compare_match: "Match",
    compare_mismatch: "No match",
    compare_invalid: "Not a valid hash (expected 8, 32, 40, 64, 96 or 128 hex characters).",

    text_section: "Text",
    text_hint: "Type or paste text …",
    text_encoding_note: "The text is hashed as UTF-8.",

    compare_files_intro: "Choose two files or drag them into the window.",
    first_file: "File 1",
    second_file: "File 2",
    files_identical: "The files are identical.",
    files_different: "The files are different.",
    compare_files_basis: "Compared using SHA-256.",

    export_file_label: "File",
    export_path_label: "Path",
    export_size_label: "Size",
    bytes_unit: "bytes",

    settings_title: "Settings",
    language_label: "Language",
    theme_label: "Appearance",
    theme_system: "Same as Windows",
    theme_light: "Light",
    theme_dark: "Dark",
    context_menu_label: "Explorer context menu",
    context_menu_checkbox: "Show entry in the right-click menu of files",
    context_menu_note: "On Windows 11 the entry appears under \"Show more options\". If the .exe is moved, the entry is updated automatically on the next start.",
    context_menu_entry: "Check with AYMS Hash Checker",
    context_menu_error: "The context menu could not be changed",

    info_title: "About",
    info_version: "Version",
    info_description: "Calculates and verifies hashes of files and text.",
    info_license: "License: MIT or Apache-2.0",
    info_repository: "Source code on GitHub",
    close_button: "Close",
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn german_locales_start_in_german() {
        assert_eq!(Language::from_locale(Some("de-CH")), Language::German);
        assert_eq!(Language::from_locale(Some("DE-de")), Language::German);
    }

    #[test]
    fn other_or_missing_locales_start_in_english() {
        assert_eq!(Language::from_locale(Some("en-US")), Language::English);
        assert_eq!(Language::from_locale(Some("fr-CH")), Language::English);
        assert_eq!(Language::from_locale(None), Language::English);
    }

    #[test]
    fn storage_codes_round_trip() {
        for language in Language::ALL {
            assert_eq!(
                Language::from_storage_code(language.storage_code()),
                Some(language)
            );
        }
        assert_eq!(Language::from_storage_code("xx"), None);
    }
}
