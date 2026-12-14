//! Export of the calculated hashes as plain text or JSON.

use crate::hashing::HashResults;
use crate::i18n::Texts;

/// Everything that is written into an export.
pub struct ExportData<'data> {
    pub file_name: &'data str,
    pub file_path: &'data str,
    pub size_bytes: Option<u64>,
    pub results: &'data HashResults,
}

impl ExportData<'_> {
    /// Human-readable text in the current user interface language.
    /// Also used for "Copy all".
    pub fn to_text(&self, texts: &Texts) -> String {
        let mut lines = vec![
            format!("{}: {}", texts.export_file_label, self.file_name),
            format!("{}: {}", texts.export_path_label, self.file_path),
        ];
        if let Some(size_bytes) = self.size_bytes {
            lines.push(format!(
                "{}: {size_bytes} {}",
                texts.export_size_label, texts.bytes_unit
            ));
        }
        lines.push(String::new());

        let name_width = self
            .results
            .iter()
            .map(|(algorithm, _)| algorithm.display_name().len())
            .max()
            .unwrap_or(0)
            + 1; // room for the colon
        for (algorithm, hash) in self.results.iter() {
            lines.push(format!("{:<name_width$}  {hash}", format!("{algorithm}:")));
        }

        let mut text = lines.join("\r\n");
        text.push_str("\r\n");
        text
    }

    /// Machine-readable JSON with English keys, independent of the
    /// user interface language.
    pub fn to_json(&self) -> String {
        let hashes: serde_json::Map<String, serde_json::Value> = self
            .results
            .iter()
            .map(|(algorithm, hash)| (algorithm.display_name().to_owned(), hash.into()))
            .collect();
        let document = serde_json::json!({
            "file": self.file_name,
            "path": self.file_path,
            "size_bytes": self.size_bytes,
            "hashes": hashes,
        });
        let mut json =
            serde_json::to_string_pretty(&document).expect("serialising a JSON value cannot fail");
        json.push('\n');
        json
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hashing::{Algorithm, hash_bytes};
    use crate::i18n::Language;

    fn sample_export(results: &HashResults) -> ExportData<'_> {
        ExportData {
            file_name: "abc.txt",
            file_path: r"C:\Temp\abc.txt",
            size_bytes: Some(3),
            results,
        }
    }

    #[test]
    fn text_export_contains_all_hashes_and_labels() {
        let results = hash_bytes(b"abc");
        let text = sample_export(&results).to_text(Language::English.texts());
        assert!(text.starts_with("File: abc.txt\r\n"));
        assert!(text.contains("Size: 3 bytes"));
        for (algorithm, hash) in results.iter() {
            assert!(text.contains(hash), "{algorithm} missing");
        }
        assert!(text.contains("SHA-256:   ba7816bf"));
    }

    #[test]
    fn json_export_is_valid_and_ordered() {
        let results = hash_bytes(b"abc");
        let json = sample_export(&results).to_json();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["file"], "abc.txt");
        assert_eq!(parsed["size_bytes"], 3);
        assert_eq!(parsed["hashes"]["MD5"], results.get(Algorithm::Md5));

        let keys: Vec<&String> = parsed["hashes"].as_object().unwrap().keys().collect();
        assert_eq!(keys[0], "SHA-256");
        assert_eq!(keys.len(), Algorithm::ALL.len());
    }
}
