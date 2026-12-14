//! Reading and writing checksum files.
//!
//! Supported formats:
//! - GNU coreutils (`sha256sum`, `md5sum`, `b3sum`, ...): `<hash>  <file>` or `<hash> *<file>`
//! - BSD / `--tag` style: `SHA256 (<file>) = <hash>`
//! - SFV (CRC32): `<file> <CRC32>`
//! - Files that only contain a bare hash

use crate::hashing::{Algorithm, is_supported_hash, normalize_hash_input};

/// One hash read from a checksum file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChecksumEntry {
    /// Lowercase hexadecimal hash.
    pub hash: String,
    /// File name as written in the checksum file, if the line contains one.
    pub file_name: Option<String>,
    /// Algorithm named in the line (BSD tag) or implied by the file extension.
    pub algorithm_hint: Option<Algorithm>,
}

/// Parses the content of a checksum file.
///
/// `file_extension` is the extension of the checksum file itself (e.g.
/// `sha256` or `sfv`); it is used as algorithm hint and to recognise SFV.
/// Lines that cannot be parsed are skipped.
pub fn parse_checksum_file(content: &str, file_extension: Option<&str>) -> Vec<ChecksumEntry> {
    let extension_algorithm = file_extension.and_then(Algorithm::from_checksum_extension);
    let is_sfv = extension_algorithm == Some(Algorithm::Crc32);

    content
        .trim_start_matches('\u{feff}')
        .lines()
        .filter_map(|line| parse_line(line.trim(), is_sfv, extension_algorithm))
        .collect()
}

fn parse_line(
    line: &str,
    is_sfv: bool,
    extension_algorithm: Option<Algorithm>,
) -> Option<ChecksumEntry> {
    if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
        return None;
    }
    if let Some(entry) = parse_bsd_line(line) {
        return Some(entry);
    }
    if is_sfv {
        return parse_sfv_line(line);
    }
    parse_gnu_line(line, extension_algorithm).or_else(|| parse_sfv_line(line))
}

/// `SHA256 (file name.iso) = abc123...`
fn parse_bsd_line(line: &str) -> Option<ChecksumEntry> {
    let (tag, rest) = line.split_once(" (")?;
    let (file_name, hash) = rest.rsplit_once(") = ")?;
    let algorithm = Algorithm::from_bsd_tag(tag.trim())?;
    let hash = normalize_hash_input(hash);
    if !is_supported_hash(&hash) || hash.len() != algorithm.hex_length() {
        return None;
    }
    Some(ChecksumEntry {
        hash,
        file_name: non_empty(file_name),
        algorithm_hint: Some(algorithm),
    })
}

/// `abc123...  file name.iso`, `abc123... *file name.iso` or just `abc123...`
fn parse_gnu_line(line: &str, extension_algorithm: Option<Algorithm>) -> Option<ChecksumEntry> {
    let hash_end = line.find(char::is_whitespace).unwrap_or(line.len());
    let hash = line[..hash_end].to_ascii_lowercase();
    if !is_supported_hash(&hash) {
        return None;
    }

    // After the hash follows one separator space and then either a second
    // space (text mode) or `*` (binary mode) before the file name.
    let mut file_name = &line[hash_end..];
    if let Some(stripped) = file_name.strip_prefix([' ', '\t']) {
        file_name = stripped;
    }
    if let Some(stripped) = file_name.strip_prefix(['*', ' ']) {
        file_name = stripped;
    }

    let algorithm_hint =
        extension_algorithm.filter(|algorithm| algorithm.hex_length() == hash.len());
    Some(ChecksumEntry {
        hash,
        file_name: non_empty(file_name),
        algorithm_hint,
    })
}

/// `file name.iso 1A2B3C4D`
fn parse_sfv_line(line: &str) -> Option<ChecksumEntry> {
    let (file_name, crc) = line.rsplit_once(char::is_whitespace)?;
    let crc = crc.to_ascii_lowercase();
    if crc.len() != Algorithm::Crc32.hex_length() || !is_supported_hash(&crc) {
        return None;
    }
    Some(ChecksumEntry {
        hash: crc,
        file_name: non_empty(file_name),
        algorithm_hint: Some(Algorithm::Crc32),
    })
}

fn non_empty(text: &str) -> Option<String> {
    let trimmed = text.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

/// Returns the last path component of a file name written in a checksum
/// file, which may use `/` or `\` and may start with `./`.
fn base_name(file_name: &str) -> &str {
    file_name.rsplit(['/', '\\']).next().unwrap_or(file_name)
}

/// Finds the entry for `file_name` (compared case-insensitively, as on
/// Windows). If the checksum file contains exactly one entry, that entry is
/// used even if its name differs, e.g. for a renamed download.
pub fn find_entry_for_file<'entries>(
    entries: &'entries [ChecksumEntry],
    file_name: &str,
) -> Option<&'entries ChecksumEntry> {
    let wanted = file_name.to_lowercase();
    entries
        .iter()
        .find(|entry| {
            entry
                .file_name
                .as_deref()
                .is_some_and(|name| base_name(name).to_lowercase() == wanted)
        })
        .or(match entries {
            [single_entry] => Some(single_entry),
            _ => None,
        })
}

/// Creates the content of a checksum file for one file in the usual format
/// of the algorithm: SFV for CRC32, GNU coreutils binary mode otherwise.
pub fn checksum_file_content(algorithm: Algorithm, hash: &str, file_name: &str) -> String {
    match algorithm {
        Algorithm::Crc32 => format!("{file_name} {}\n", hash.to_ascii_uppercase()),
        _ => format!("{hash} *{file_name}\n"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHA256_ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    #[test]
    fn parses_gnu_text_and_binary_mode() {
        let content = format!("{SHA256_ABC}  my file.iso\n{SHA256_ABC} *other.zip\n");
        let entries = parse_checksum_file(&content, Some("sha256"));
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].file_name.as_deref(), Some("my file.iso"));
        assert_eq!(entries[1].file_name.as_deref(), Some("other.zip"));
        assert_eq!(entries[0].algorithm_hint, Some(Algorithm::Sha256));
    }

    #[test]
    fn parses_bsd_style() {
        let content = format!("SHA256 (setup (x64).exe) = {}", SHA256_ABC.to_uppercase());
        let entries = parse_checksum_file(&content, None);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].hash, SHA256_ABC);
        assert_eq!(entries[0].file_name.as_deref(), Some("setup (x64).exe"));
        assert_eq!(entries[0].algorithm_hint, Some(Algorithm::Sha256));
    }

    #[test]
    fn parses_sfv_and_skips_comments() {
        let content = "; Generated by some tool\r\nfile one.bin 352441C2\r\n";
        let entries = parse_checksum_file(content, Some("sfv"));
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].hash, "352441c2");
        assert_eq!(entries[0].file_name.as_deref(), Some("file one.bin"));
    }

    #[test]
    fn parses_bare_hash_with_bom() {
        let content = format!("\u{feff}{SHA256_ABC}\n");
        let entries = parse_checksum_file(&content, None);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].file_name, None);
    }

    #[test]
    fn ignores_invalid_lines() {
        let entries = parse_checksum_file("hello world\nnot a hash at all\n", Some("sha256"));
        assert!(entries.is_empty());
    }

    #[test]
    fn finds_entry_by_name_case_insensitively_and_ignores_paths() {
        let content = format!(
            "{SHA256_ABC}  ./dist/App.zip\n{}  other.zip\n",
            "0".repeat(64)
        );
        let entries = parse_checksum_file(&content, None);
        let entry = find_entry_for_file(&entries, "app.ZIP").expect("entry must be found");
        assert_eq!(entry.hash, SHA256_ABC);
        assert!(find_entry_for_file(&entries, "missing.zip").is_none());
    }

    #[test]
    fn single_entry_is_used_even_if_name_differs() {
        let content = format!("{SHA256_ABC}  original.iso\n");
        let entries = parse_checksum_file(&content, None);
        assert!(find_entry_for_file(&entries, "original (1).iso").is_some());
    }

    #[test]
    fn written_files_can_be_read_back() {
        for algorithm in Algorithm::ALL {
            let hash = "a".repeat(algorithm.hex_length());
            let content = checksum_file_content(algorithm, &hash, "my file.bin");
            let entries = parse_checksum_file(&content, Some(algorithm.checksum_extension()));
            assert_eq!(entries.len(), 1, "{algorithm}");
            assert_eq!(entries[0].hash, hash, "{algorithm}");
            assert_eq!(
                entries[0].file_name.as_deref(),
                Some("my file.bin"),
                "{algorithm}"
            );
        }
    }
}
