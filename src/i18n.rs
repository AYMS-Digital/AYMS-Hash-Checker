//! User interface texts in German and English.

/// Languages the user interface can be switched to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    German,
    English,
}

impl Language {
    /// All languages in the order they appear in the language switch.
    pub const ALL: [Language; 2] = [Language::German, Language::English];

    /// Short label for the language switch.
    pub fn short_label(self) -> &'static str {
        match self {
            Language::German => "DE",
            Language::English => "EN",
        }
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
    pub language_label: &'static str,
    pub file_section: &'static str,
    pub choose_file_button: &'static str,
    pub no_file_selected: &'static str,
    pub drop_hint: &'static str,
    pub drop_overlay: &'static str,
    pub file_size_label: &'static str,
    pub calculating: &'static str,
    pub cancel_button: &'static str,
    pub cancelled: &'static str,
    pub read_error: &'static str,
    pub results_section: &'static str,
    pub results_placeholder: &'static str,
    pub copy_button: &'static str,
    pub copy_tooltip: &'static str,
    pub compare_section: &'static str,
    pub compare_hint: &'static str,
    pub compare_waiting: &'static str,
    pub compare_match: &'static str,
    pub compare_mismatch: &'static str,
    pub compare_invalid: &'static str,
}

static GERMAN: Texts = Texts {
    language_label: "Sprache",
    file_section: "Datei",
    choose_file_button: "Datei auswählen …",
    no_file_selected: "Keine Datei ausgewählt.",
    drop_hint: "Datei auswählen oder ins Fenster ziehen.",
    drop_overlay: "Datei hier ablegen",
    file_size_label: "Grösse",
    calculating: "Berechne Hashes …",
    cancel_button: "Abbrechen",
    cancelled: "Berechnung abgebrochen.",
    read_error: "Die Datei konnte nicht gelesen werden",
    results_section: "Hashes",
    results_placeholder: "Noch keine Hashes berechnet.",
    copy_button: "Kopieren",
    copy_tooltip: "Hash in die Zwischenablage kopieren",
    compare_section: "Vergleichen",
    compare_hint: "Erwarteten Hash hier einfügen (MD5, SHA-1, SHA-256 oder SHA-512)",
    compare_waiting: "Der Vergleich ist möglich, sobald die Hashes berechnet sind.",
    compare_match: "Übereinstimmung",
    compare_mismatch: "Keine Übereinstimmung",
    compare_invalid: "Kein gültiger MD5-, SHA-1-, SHA-256- oder SHA-512-Hash.",
};

static ENGLISH: Texts = Texts {
    language_label: "Language",
    file_section: "File",
    choose_file_button: "Choose file …",
    no_file_selected: "No file selected.",
    drop_hint: "Choose a file or drag it into the window.",
    drop_overlay: "Drop file here",
    file_size_label: "Size",
    calculating: "Calculating hashes …",
    cancel_button: "Cancel",
    cancelled: "Calculation cancelled.",
    read_error: "The file could not be read",
    results_section: "Hashes",
    results_placeholder: "No hashes calculated yet.",
    copy_button: "Copy",
    copy_tooltip: "Copy hash to clipboard",
    compare_section: "Compare",
    compare_hint: "Paste the expected hash here (MD5, SHA-1, SHA-256 or SHA-512)",
    compare_waiting: "Comparison is available once the hashes are calculated.",
    compare_match: "Match",
    compare_mismatch: "No match",
    compare_invalid: "Not a valid MD5, SHA-1, SHA-256 or SHA-512 hash.",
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
}
