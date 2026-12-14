//! Core logic of AYMS Hash Checker: streaming hashing, hash comparison,
//! checksum files, export and the user interface texts in German and English.
//!
//! The GUI itself lives in the binary (`src/main.rs`, `src/app.rs`) and is
//! Windows-only; everything in this library is platform independent.

pub mod checksum_file;
pub mod export;
pub mod format;
pub mod hashing;
pub mod i18n;
