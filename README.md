# AYMS Hash Checker

A small Windows desktop app written in Rust to calculate and verify file hashes.

[![CI](https://github.com/AYMS-Digital/AYMS-Hash-Checker/actions/workflows/ci.yml/badge.svg)](https://github.com/AYMS-Digital/AYMS-Hash-Checker/actions/workflows/ci.yml)

## Features

- Calculates **MD5**, **SHA-1**, **SHA-256** and **SHA-512** of a file in a single read pass
- Choose a file with the file dialog or simply **drag and drop** it into the window
- **Compare** with an expected hash: paste it in, the algorithm is detected automatically by its length and the result is shown as match or no match
- Case and spaces in the pasted hash are ignored
- Copy any hash to the clipboard with one click
- Progress bar for large files, calculation can be cancelled
- User interface in **German** and **English**, switchable at any time (starts in German if Windows is set to German)
- Single portable `.exe`, no installation required

## Download

Get the latest `AYMS-Hash-Checker-<version>-windows-x64.exe` from the [Releases](https://github.com/AYMS-Digital/AYMS-Hash-Checker/releases) page and run it.

The executable is not code-signed, so Windows SmartScreen may show a warning on first start
("More info" → "Run anyway").

## Usage

1. Click **Choose file …** or drag a file into the window.
2. The four hashes are calculated in the background.
3. To verify a download, paste the hash published by the vendor into the **Compare** field.
   The matching row is highlighted green, a mismatch red.

## Build from source

Requirements: Windows 10/11 and the [Rust toolchain](https://rustup.rs/) (1.95 or newer).

```powershell
git clone https://github.com/AYMS-Digital/AYMS-Hash-Checker.git
cd AYMS-Hash-Checker
cargo build --release
```

The executable is created at `target\release\ayms-hash-checker.exe`.

Run the tests with:

```powershell
cargo test
```

## Project structure

| Path | Content |
|---|---|
| `src/main.rs` | Entry point, window setup |
| `src/app.rs` | User interface (egui) and background calculation |
| `src/hashing.rs` | Streaming hashing, hash comparison, unit tests |
| `src/i18n.rs` | German and English texts |

Built with [egui/eframe](https://github.com/emilk/egui) and the
[RustCrypto](https://github.com/RustCrypto/hashes) hash implementations.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT License ([LICENSE-MIT](LICENSE-MIT))

at your option.
