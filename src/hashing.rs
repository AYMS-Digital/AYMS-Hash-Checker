//! Streaming calculation of MD5, SHA-1, SHA-256 and SHA-512 in a single pass,
//! plus comparison of a user-supplied hash against the calculated results.

use std::fmt;
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use md5::Md5;
use sha1::Sha1;
use sha2::{Digest, Sha256, Sha512};

/// Size of the read buffer. 1 MiB keeps the number of system calls low
/// while still allowing fine-grained progress updates on large files.
const READ_BUFFER_SIZE: usize = 1024 * 1024;

/// The hash algorithms supported by the application.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Algorithm {
    Md5,
    Sha1,
    Sha256,
    Sha512,
}

impl Algorithm {
    /// All algorithms in the order they are shown in the user interface.
    pub const ALL: [Algorithm; 4] = [
        Algorithm::Md5,
        Algorithm::Sha1,
        Algorithm::Sha256,
        Algorithm::Sha512,
    ];

    /// Human-readable name of the algorithm.
    pub fn display_name(self) -> &'static str {
        match self {
            Algorithm::Md5 => "MD5",
            Algorithm::Sha1 => "SHA-1",
            Algorithm::Sha256 => "SHA-256",
            Algorithm::Sha512 => "SHA-512",
        }
    }

    /// Length of the hash as a hexadecimal string.
    pub fn hex_length(self) -> usize {
        match self {
            Algorithm::Md5 => 32,
            Algorithm::Sha1 => 40,
            Algorithm::Sha256 => 64,
            Algorithm::Sha512 => 128,
        }
    }

    /// Determines the algorithm from the length of a hexadecimal hash.
    /// The four supported lengths are unique, so the mapping is unambiguous.
    pub fn from_hex_length(length: usize) -> Option<Algorithm> {
        Algorithm::ALL
            .into_iter()
            .find(|algorithm| algorithm.hex_length() == length)
    }
}

impl fmt::Display for Algorithm {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.display_name())
    }
}

/// The calculated hashes of one file, as lowercase hexadecimal strings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HashResults {
    pub md5: String,
    pub sha1: String,
    pub sha256: String,
    pub sha512: String,
}

impl HashResults {
    /// Returns the hash for the given algorithm.
    pub fn get(&self, algorithm: Algorithm) -> &str {
        match algorithm {
            Algorithm::Md5 => &self.md5,
            Algorithm::Sha1 => &self.sha1,
            Algorithm::Sha256 => &self.sha256,
            Algorithm::Sha512 => &self.sha512,
        }
    }
}

/// Errors that can occur while hashing.
#[derive(Debug)]
pub enum HashError {
    /// The file could not be opened or read.
    Io(io::Error),
    /// The user cancelled the calculation.
    Cancelled,
}

impl fmt::Display for HashError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HashError::Io(error) => write!(formatter, "{error}"),
            HashError::Cancelled => formatter.write_str("cancelled"),
        }
    }
}

impl std::error::Error for HashError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            HashError::Io(error) => Some(error),
            HashError::Cancelled => None,
        }
    }
}

impl From<io::Error> for HashError {
    fn from(error: io::Error) -> Self {
        HashError::Io(error)
    }
}

/// Calculates all four hashes of the file at `path` in a single read pass.
///
/// `processed_bytes` is updated after every chunk so another thread can show
/// progress. Setting `cancel_requested` to `true` stops the calculation at the
/// next chunk boundary.
pub fn hash_file(
    path: &Path,
    processed_bytes: &AtomicU64,
    cancel_requested: &AtomicBool,
) -> Result<HashResults, HashError> {
    let file = File::open(path)?;
    hash_reader(file, processed_bytes, cancel_requested)
}

/// Calculates all four hashes of everything readable from `reader`.
///
/// See [`hash_file`] for the meaning of the progress and cancel parameters.
pub fn hash_reader<R: Read>(
    mut reader: R,
    processed_bytes: &AtomicU64,
    cancel_requested: &AtomicBool,
) -> Result<HashResults, HashError> {
    let mut md5_hasher = Md5::new();
    let mut sha1_hasher = Sha1::new();
    let mut sha256_hasher = Sha256::new();
    let mut sha512_hasher = Sha512::new();

    let mut buffer = vec![0_u8; READ_BUFFER_SIZE];
    processed_bytes.store(0, Ordering::Relaxed);

    loop {
        if cancel_requested.load(Ordering::Relaxed) {
            return Err(HashError::Cancelled);
        }

        let bytes_read = match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(count) => count,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(HashError::Io(error)),
        };

        let chunk = &buffer[..bytes_read];
        md5_hasher.update(chunk);
        sha1_hasher.update(chunk);
        sha256_hasher.update(chunk);
        sha512_hasher.update(chunk);

        processed_bytes.fetch_add(bytes_read as u64, Ordering::Relaxed);
    }

    Ok(HashResults {
        md5: to_lower_hex(&md5_hasher.finalize()),
        sha1: to_lower_hex(&sha1_hasher.finalize()),
        sha256: to_lower_hex(&sha256_hasher.finalize()),
        sha512: to_lower_hex(&sha512_hasher.finalize()),
    })
}

/// Encodes bytes as a lowercase hexadecimal string.
fn to_lower_hex(bytes: &[u8]) -> String {
    const HEX_DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut hex = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        hex.push(HEX_DIGITS[usize::from(byte >> 4)] as char);
        hex.push(HEX_DIGITS[usize::from(byte & 0x0f)] as char);
    }
    hex
}

/// Result of comparing a user-supplied hash with the calculated hashes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompareOutcome {
    /// Nothing was entered.
    Empty,
    /// The input is not a hexadecimal hash of a supported length.
    InvalidFormat,
    /// The input matches the calculated hash of the detected algorithm.
    Match(Algorithm),
    /// The input has the format of the detected algorithm but differs.
    Mismatch(Algorithm),
}

/// Removes all whitespace and converts the input to lowercase, so hashes
/// copied with spaces, line breaks or in uppercase are still recognised.
pub fn normalize_hash_input(input: &str) -> String {
    input
        .chars()
        .filter(|character| !character.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Detects the algorithm of `expected_hash` by its length and compares it
/// with the corresponding calculated hash.
pub fn compare_hash(expected_hash: &str, results: &HashResults) -> CompareOutcome {
    let normalized = normalize_hash_input(expected_hash);
    if normalized.is_empty() {
        return CompareOutcome::Empty;
    }
    if !normalized
        .chars()
        .all(|character| character.is_ascii_hexdigit())
    {
        return CompareOutcome::InvalidFormat;
    }
    match Algorithm::from_hex_length(normalized.len()) {
        Some(algorithm) if results.get(algorithm) == normalized => CompareOutcome::Match(algorithm),
        Some(algorithm) => CompareOutcome::Mismatch(algorithm),
        None => CompareOutcome::InvalidFormat,
    }
}

/// Formats a byte count with binary units (KiB, MiB, ...) and one decimal.
pub fn format_file_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["KiB", "MiB", "GiB", "TiB", "PiB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut size = bytes as f64 / 1024.0;
    let mut unit_index = 0;
    while size >= 1024.0 && unit_index < UNITS.len() - 1 {
        size /= 1024.0;
        unit_index += 1;
    }
    format!("{size:.1} {}", UNITS[unit_index])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn hash_bytes(data: &[u8]) -> HashResults {
        let processed = AtomicU64::new(0);
        let cancel = AtomicBool::new(false);
        hash_reader(Cursor::new(data), &processed, &cancel).expect("hashing must succeed")
    }

    #[test]
    fn known_vectors_for_abc() {
        let results = hash_bytes(b"abc");
        assert_eq!(results.md5, "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(results.sha1, "a9993e364706816aba3e25717850c26c9cd0d89d");
        assert_eq!(
            results.sha256,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            results.sha512,
            "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a\
             2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f"
        );
    }

    #[test]
    fn known_vectors_for_empty_input() {
        let results = hash_bytes(b"");
        assert_eq!(results.md5, "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(results.sha1, "da39a3ee5e6b4b0d3255bfef95601890afd80709");
        assert_eq!(
            results.sha256,
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    #[test]
    fn input_larger_than_buffer_matches_single_chunk_result() {
        // Spans several read chunks to make sure chunked hashing is correct.
        let data: Vec<u8> = (0..(READ_BUFFER_SIZE * 2 + 123))
            .map(|index| (index % 251) as u8)
            .collect();
        let processed = AtomicU64::new(0);
        let cancel = AtomicBool::new(false);
        let results = hash_reader(Cursor::new(&data), &processed, &cancel).unwrap();

        assert_eq!(processed.load(Ordering::Relaxed), data.len() as u64);
        assert_eq!(results.sha256, to_lower_hex(&Sha256::digest(&data)));
        assert_eq!(results.md5, to_lower_hex(&Md5::digest(&data)));
    }

    #[test]
    fn cancellation_stops_hashing() {
        let processed = AtomicU64::new(0);
        let cancel = AtomicBool::new(true);
        let outcome = hash_reader(Cursor::new(b"data"), &processed, &cancel);
        assert!(matches!(outcome, Err(HashError::Cancelled)));
    }

    #[test]
    fn compare_detects_algorithm_and_ignores_case_and_whitespace() {
        let results = hash_bytes(b"abc");
        assert_eq!(
            compare_hash("  900150983CD24FB0 d6963f7d28e17f72\n", &results),
            CompareOutcome::Match(Algorithm::Md5)
        );
        assert_eq!(
            compare_hash(&results.sha512, &results),
            CompareOutcome::Match(Algorithm::Sha512)
        );
        assert_eq!(
            compare_hash("a9993e364706816aba3e25717850c26c9cd0d89e", &results),
            CompareOutcome::Mismatch(Algorithm::Sha1)
        );
    }

    #[test]
    fn compare_rejects_invalid_input() {
        let results = hash_bytes(b"abc");
        assert_eq!(compare_hash("   ", &results), CompareOutcome::Empty);
        assert_eq!(compare_hash("xyz", &results), CompareOutcome::InvalidFormat);
        assert_eq!(
            compare_hash("abcd", &results),
            CompareOutcome::InvalidFormat
        );
        assert_eq!(
            compare_hash(&"g".repeat(64), &results),
            CompareOutcome::InvalidFormat
        );
    }

    #[test]
    fn file_sizes_are_formatted_with_binary_units() {
        assert_eq!(format_file_size(0), "0 B");
        assert_eq!(format_file_size(1023), "1023 B");
        assert_eq!(format_file_size(1536), "1.5 KiB");
        assert_eq!(format_file_size(5 * 1024 * 1024 * 1024), "5.0 GiB");
    }
}
