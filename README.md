# AYMS Hash Checker

A Windows desktop app written in Rust to calculate and verify hashes of files and text.

[![CI](https://github.com/AYMS-Digital/AYMS-Hash-Checker/actions/workflows/ci.yml/badge.svg)](https://github.com/AYMS-Digital/AYMS-Hash-Checker/actions/workflows/ci.yml)

## Features

- **8 algorithms**, the most common first: SHA-256, MD5, SHA-1, SHA-512, CRC32, SHA-384, SHA3-256, BLAKE3 – all calculated in a single read pass
- **File hashing**: choose a file, drag and drop it into the window, open it with the app or use the Explorer context menu
- **Text hashing**: hashes are updated live while typing (UTF-8)
- **Compare with an expected hash**: paste it in, the algorithm is detected automatically by its length; case and spaces are ignored
- **Checksum files**
  - Load `.sha256`, `.md5`, `.sha1`, `.sha512`, `.sha384`, `.sha3-256`, `.b3` and `.sfv` files and verify the selected file automatically (GNU, BSD and SFV formats)
  - Save a checksum file for the selected file in the matching format
- **Compare two files** to check whether they are identical
- **Copy** single hashes or all at once, **export** as TXT or JSON
- Progress bar with **speed and remaining time**, calculation can be cancelled
- **German and English** user interface
- **Light, dark or Windows theme**
- Settings and window size are remembered
- Single `.exe`, no installation required

## Download

Get the latest `AYMS-Hash-Checker-<version>-windows-x64.exe` from the [Releases](https://github.com/AYMS-Digital/AYMS-Hash-Checker/releases) page and run it.

The executable is not code-signed, so Windows SmartScreen may show a warning on first start
("More info" → "Run anyway").

## Usage

### Verify a file

1. Click **Choose file …**, drag the file into the window or drop it onto the `.exe`.
2. Paste the hash published by the vendor into the **Compare** field – or click
   **Load checksum file …** and select the `.sha256` (or similar) file that came with the download.
3. The matching row is highlighted green, a mismatch red.

### Explorer context menu

Enable it in **Settings → Explorer context menu**. Files then get the entry
"Check with AYMS Hash Checker" in their right-click menu (on Windows 11 under "Show more options").

The entry is registered for the current user only (`HKEY_CURRENT_USER\Software\Classes\*\shell\AYMSHashChecker`),
no administrator rights are needed. Disable it in the settings before deleting the app.
If the `.exe` is moved, the entry is updated automatically on the next start.

### Command line

```powershell
ayms-hash-checker.exe "C:\Downloads\file.iso"
```

starts the app and hashes the given file right away.

## Settings

Language, theme and window size are stored in
`%APPDATA%\AYMS Hash Checker\data\app.ron`. Delete this folder to reset the app.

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

## Releases

A release is published automatically when the version in `Cargo.toml` is increased and pushed.
See [CHANGELOG.md](CHANGELOG.md) for the changes in each version.

## Project structure

| Path | Content |
|---|---|
| `src/main.rs` | Entry point, window setup, command line argument |
| `src/app.rs` | User interface (egui): tabs, settings, about window |
| `src/job.rs` | Background hash calculation with progress |
| `src/context_menu.rs` | Explorer context menu entry (registry) |
| `src/hashing.rs` | Hash algorithms, streaming hashing, comparison |
| `src/checksum_file.rs` | Reading and writing checksum files |
| `src/export.rs` | TXT and JSON export |
| `src/format.rs` | File size, speed and duration formatting |
| `src/i18n.rs` | German and English texts |
| `build.rs` | Embeds icon and version information into the `.exe` |

Built with [egui/eframe](https://github.com/emilk/egui), the
[RustCrypto](https://github.com/RustCrypto/hashes) hash implementations,
[BLAKE3](https://github.com/BLAKE3-team/BLAKE3) and [crc32fast](https://github.com/srijs/rust-crc32fast).

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT License ([LICENSE-MIT](LICENSE-MIT))

at your option.
