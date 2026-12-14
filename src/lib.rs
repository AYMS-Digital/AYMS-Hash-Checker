//! Core logic of AYMS Hash Checker: streaming file hashing, hash comparison
//! and the user interface texts in German and English.
//!
//! The GUI itself lives in the binary (`src/main.rs`, `src/app.rs`) and is
//! Windows-only; everything in this library is platform independent.

pub mod hashing;
pub mod i18n;
