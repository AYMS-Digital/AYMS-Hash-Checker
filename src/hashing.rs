//! Streaming calculation of all supported hash algorithms in a single pass,
//! plus comparison of a user-supplied hash against the calculated results.

use std::fmt;
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use md5::Md5;
use sha1::Sha1;
use sha2::{Digest, Sha256, Sha384, Sha512};
use sha3::Sha3_256;

/// Size of the read buffer. 1 MiB keeps the number of system calls low
/// while still allowing fine-grained progress updates on large files.
const READ_BUFFER_SIZE: usize = 1024 * 1024;

/// The hash algorithms supported by the application.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Algorithm {
    Sha256,
    Md5,
    Sha1,
    Sha512,
    Crc32,
    Sha384,
    Sha3_256,
    Blake3,
}

impl Algorithm {
    /// All algorithms in display order: the most widely used ones first.
    pub const ALL: [Algorithm; 8] = [
        Algorithm::Sha256,
        Algorithm::Md5,
        Algorithm::Sha1,
        Algorithm::Sha512,
        Algorithm::Crc32,
        Algorithm::Sha384,
        Algorithm::Sha3_256,
        Algorithm::Blake3,
    ];

    /// Human-readable name of the algorithm.
    pub fn display_name(self) -> &'static str {
        match self {
            Algorithm::Sha256 => "SHA-256",
            Algorithm::Md5 => "MD5",
            Algorithm::Sha1 => "SHA-1",
            Algorithm::Sha512 => "SHA-512",
            Algorithm::Crc32 => "CRC32",
            Algorithm::Sha384 => "SHA-384",
            Algorithm::Sha3_256 => "SHA3-256",
            Algorithm::Blake3 => "BLAKE3",
        }
    }

    /// Length of the hash as a hexadecimal string.
    pub fn hex_length(self) -> usize {
        match self {
            Algorithm::Crc32 => 8,
            Algorithm::Md5 => 32,
            Algorithm::Sha1 => 40,
            Algorithm::Sha256 | Algorithm::Sha3_256 | Algorithm::Blake3 => 64,
            Algorithm::Sha384 => 96,
            Algorithm::Sha512 => 128,
        }
    }

    /// All algorithms whose hexadecimal hashes have the given length.
    /// SHA-256, SHA3-256 and BLAKE3 share a length of 64 characters,
    /// all other lengths are unique.
    pub fn with_hex_length(length: usize) -> Vec<Algorithm> {
        Algorithm::ALL
            .into_iter()
            .filter(|algorithm| algorithm.hex_length() == length)
            .collect()
    }

    /// Usual file extension of a checksum file for this algorithm
    /// (without the leading dot).
    pub fn checksum_extension(self) -> &'static str {
        match self {
            Algorithm::Sha256 => "sha256",
            Algorithm::Md5 => "md5",
            Algorithm::Sha1 => "sha1",
            Algorithm::Sha512 => "sha512",
            Algorithm::Crc32 => "sfv",
            Algorithm::Sha384 => "sha384",
            Algorithm::Sha3_256 => "sha3-256",
            Algorithm::Blake3 => "b3",
        }
    }

    /// Determines the algorithm from a checksum file extension
    /// such as `sha256` or `.MD5`.
    pub fn from_checksum_extension(extension: &str) -> Option<Algorithm> {
        let normalized = extension.trim_start_matches('.').to_ascii_lowercase();
        Algorithm::ALL
            .into_iter()
            .find(|algorithm| algorithm.checksum_extension() == normalized)
    }

    /// Determines the algorithm from the tag used in BSD-style checksum
    /// lines, e.g. `SHA256 (file.iso) = ...`.
    pub fn from_bsd_tag(tag: &str) -> Option<Algorithm> {
        let normalized: String = tag
            .chars()
            .filter(|character| *character != '-' && *character != '_')
            .flat_map(char::to_uppercase)
            .collect();
        match normalized.as_str() {
            "SHA256" => Some(Algorithm::Sha256),
            "MD5" => Some(Algorithm::Md5),
            "SHA1" => Some(Algorithm::Sha1),
            "SHA512" => Some(Algorithm::Sha512),
            "CRC32" => Some(Algorithm::Crc32),
            "SHA384" => Some(Algorithm::Sha384),
            "SHA3256" => Some(Algorithm::Sha3_256),
            "BLAKE3" => Some(Algorithm::Blake3),
            _ => None,
        }
    }
}

impl fmt::Display for Algorithm {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.display_name())
    }
}

/// The calculated hashes, as lowercase hexadecimal strings,
/// in the order of [`Algorithm::ALL`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HashResults {
    hashes: Vec<(Algorithm, String)>,
}

impl HashResults {
    /// Returns the hash for the given algorithm.
    pub fn get(&self, algorithm: Algorithm) -> &str {
        self.hashes
            .iter()
            .find(|(candidate, _)| *candidate == algorithm)
            .map(|(_, hash)| hash.as_str())
            .unwrap_or_default()
    }

    /// Iterates over all algorithms and their hashes in display order.
    pub fn iter(&self) -> impl Iterator<Item = (Algorithm, &str)> {
        self.hashes
            .iter()
            .map(|(algorithm, hash)| (*algorithm, hash.as_str()))
    }
}

/// Feeds data into all supported hash algorithms at once.
struct MultiHasher {
    sha256: Sha256,
    md5: Md5,
    sha1: Sha1,
    sha512: Sha512,
    crc32: crc32fast::Hasher,
    sha384: Sha384,
    sha3_256: Sha3_256,
    blake3: blake3::Hasher,
}

impl MultiHasher {
    fn new() -> Self {
        Self {
            sha256: Sha256::new(),
            md5: Md5::new(),
            sha1: Sha1::new(),
            sha512: Sha512::new(),
            crc32: crc32fast::Hasher::new(),
            sha384: Sha384::new(),
            sha3_256: Sha3_256::new(),
            blake3: blake3::Hasher::new(),
        }
    }

    fn update(&mut self, chunk: &[u8]) {
        self.sha256.update(chunk);
        self.md5.update(chunk);
        self.sha1.update(chunk);
        self.sha512.update(chunk);
        self.crc32.update(chunk);
        self.sha384.update(chunk);
        self.sha3_256.update(chunk);
        self.blake3.update(chunk);
    }

    /// Finishes all algorithms. The order matches [`Algorithm::ALL`].
    fn finalize(self) -> HashResults {
        let hashes = vec![
            (Algorithm::Sha256, to_lower_hex(&self.sha256.finalize())),
            (Algorithm::Md5, to_lower_hex(&self.md5.finalize())),
            (Algorithm::Sha1, to_lower_hex(&self.sha1.finalize())),
            (Algorithm::Sha512, to_lower_hex(&self.sha512.finalize())),
            (Algorithm::Crc32, format!("{:08x}", self.crc32.finalize())),
            (Algorithm::Sha384, to_lower_hex(&self.sha384.finalize())),
            (Algorithm::Sha3_256, to_lower_hex(&self.sha3_256.finalize())),
            (
                Algorithm::Blake3,
                self.blake3.finalize().to_hex().to_string(),
            ),
        ];
        HashResults { hashes }
    }
}

/// Errors that can occur while hashing a file.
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

/// Calculates all hashes of in-memory data, e.g. text entered by the user.
pub fn hash_bytes(data: &[u8]) -> HashResults {
    let mut hasher = MultiHasher::new();
    hasher.update(data);
    hasher.finalize()
}

/// Calculates all hashes of the file at `path` in a single read pass.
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

/// Calculates all hashes of everything readable from `reader`.
///
/// See [`hash_file`] for the meaning of the progress and cancel parameters.
pub fn hash_reader<R: Read>(
    mut reader: R,
    processed_bytes: &AtomicU64,
    cancel_requested: &AtomicBool,
) -> Result<HashResults, HashError> {
    let mut hasher = MultiHasher::new();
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

        hasher.update(&buffer[..bytes_read]);
        processed_bytes.fetch_add(bytes_read as u64, Ordering::Relaxed);
    }

    Ok(hasher.finalize())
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompareOutcome {
    /// Nothing was entered.
    Empty,
    /// The input is not a hexadecimal hash of a supported length.
    InvalidFormat,
    /// The input matches the calculated hash of this algorithm.
    Match(Algorithm),
    /// The input has a supported length but matches none of the
    /// algorithms with that length.
    Mismatch(Vec<Algorithm>),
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

/// Returns `true` if `hash` consists only of hexadecimal digits and has the
/// length of one of the supported algorithms.
pub fn is_supported_hash(hash: &str) -> bool {
    !hash.is_empty()
        && hash.chars().all(|character| character.is_ascii_hexdigit())
        && !Algorithm::with_hex_length(hash.len()).is_empty()
}

/// Compares `expected_hash` with every calculated hash of the same length.
pub fn compare_hash(expected_hash: &str, results: &HashResults) -> CompareOutcome {
    let normalized = normalize_hash_input(expected_hash);
    if normalized.is_empty() {
        return CompareOutcome::Empty;
    }
    if !is_supported_hash(&normalized) {
        return CompareOutcome::InvalidFormat;
    }

    let candidates = Algorithm::with_hex_length(normalized.len());
    match candidates
        .iter()
        .find(|algorithm| results.get(**algorithm) == normalized)
    {
        Some(algorithm) => CompareOutcome::Match(*algorithm),
        None => CompareOutcome::Mismatch(candidates),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn known_vectors_for_abc() {
        let results = hash_bytes(b"abc");
        assert_eq!(
            results.get(Algorithm::Md5),
            "900150983cd24fb0d6963f7d28e17f72"
        );
        assert_eq!(
            results.get(Algorithm::Sha1),
            "a9993e364706816aba3e25717850c26c9cd0d89d"
        );
        assert_eq!(
            results.get(Algorithm::Sha256),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            results.get(Algorithm::Sha384),
            "cb00753f45a35e8bb5a03d699ac65007272c32ab0eded1631a8b605a43ff5bed\
             8086072ba1e7cc2358baeca134c825a7"
        );
        assert_eq!(
            results.get(Algorithm::Sha512),
            "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a\
             2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f"
        );
        assert_eq!(
            results.get(Algorithm::Sha3_256),
            "3a985da74fe225b2045c172d6bd390bd855f086e3e9d525b46bfe24511431532"
        );
        assert_eq!(
            results.get(Algorithm::Blake3),
            "6437b3ac38465133ffb63b75273a8db548c558465d79db03fd359c6cd5bd9d85"
        );
        assert_eq!(results.get(Algorithm::Crc32), "352441c2");
    }

    #[test]
    fn known_vectors_for_empty_input() {
        let results = hash_bytes(b"");
        assert_eq!(
            results.get(Algorithm::Md5),
            "d41d8cd98f00b204e9800998ecf8427e"
        );
        assert_eq!(
            results.get(Algorithm::Sha256),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(results.get(Algorithm::Crc32), "00000000");
    }

    #[test]
    fn results_are_in_display_order() {
        let results = hash_bytes(b"abc");
        let order: Vec<Algorithm> = results.iter().map(|(algorithm, _)| algorithm).collect();
        assert_eq!(order, Algorithm::ALL.to_vec());
        for (algorithm, hash) in results.iter() {
            assert_eq!(hash.len(), algorithm.hex_length(), "{algorithm}");
        }
    }

    #[test]
    fn chunked_file_hashing_matches_in_memory_hashing() {
        // Spans several read chunks to make sure chunked hashing is correct.
        let data: Vec<u8> = (0..(READ_BUFFER_SIZE * 2 + 123))
            .map(|index| (index % 251) as u8)
            .collect();
        let processed = AtomicU64::new(0);
        let cancel = AtomicBool::new(false);
        let streamed = hash_reader(Cursor::new(&data), &processed, &cancel).unwrap();

        assert_eq!(processed.load(Ordering::Relaxed), data.len() as u64);
        assert_eq!(streamed, hash_bytes(&data));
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
            compare_hash("352441C2", &results),
            CompareOutcome::Match(Algorithm::Crc32)
        );
        assert_eq!(
            compare_hash(results.get(Algorithm::Blake3), &results),
            CompareOutcome::Match(Algorithm::Blake3)
        );
        assert_eq!(
            compare_hash(results.get(Algorithm::Sha3_256), &results),
            CompareOutcome::Match(Algorithm::Sha3_256)
        );
    }

    #[test]
    fn mismatch_lists_all_algorithms_with_that_length() {
        let results = hash_bytes(b"abc");
        assert_eq!(
            compare_hash(&"0".repeat(64), &results),
            CompareOutcome::Mismatch(vec![
                Algorithm::Sha256,
                Algorithm::Sha3_256,
                Algorithm::Blake3
            ])
        );
        assert_eq!(
            compare_hash("a9993e364706816aba3e25717850c26c9cd0d89e", &results),
            CompareOutcome::Mismatch(vec![Algorithm::Sha1])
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
    fn extensions_and_bsd_tags_map_to_algorithms() {
        for algorithm in Algorithm::ALL {
            assert_eq!(
                Algorithm::from_checksum_extension(algorithm.checksum_extension()),
                Some(algorithm)
            );
        }
        assert_eq!(
            Algorithm::from_checksum_extension(".SHA256"),
            Some(Algorithm::Sha256)
        );
        assert_eq!(Algorithm::from_checksum_extension("txt"), None);
        assert_eq!(
            Algorithm::from_bsd_tag("SHA3-256"),
            Some(Algorithm::Sha3_256)
        );
        assert_eq!(Algorithm::from_bsd_tag("sha512"), Some(Algorithm::Sha512));
        assert_eq!(Algorithm::from_bsd_tag("XYZ"), None);
    }
}
