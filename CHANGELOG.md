# Changelog

All notable changes to this project are documented in this file.
The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/)
and the project follows [Semantic Versioning](https://semver.org/).

## [1.1.0] – 2026-12-14

### Added

- New algorithms: CRC32, SHA-384, SHA3-256 and BLAKE3 (most common algorithms listed first)
- Load checksum files (`.sha256`, `.md5`, `.sha1`, `.sha512`, `.sha384`, `.sha3-256`, `.b3`, `.sfv`; GNU, BSD and SFV formats) and verify the selected file
- Save a checksum file for the selected file
- Text tab: hash text live while typing
- "Compare files" tab to check whether two files are identical
- Start with a file as command line argument (also "Open with" and dropping a file onto the `.exe`)
- Optional Explorer context menu entry "Check with AYMS Hash Checker" (current user only)
- Export results as TXT or JSON, "Copy all" button
- Application icon for the window and the `.exe`
- Settings window: language, light/dark/Windows theme, context menu
- Settings and window size are remembered
- Speed and remaining time while hashing
- About window with version, license and link to the repository

### Changed

- Hash comparison now checks all algorithms with the same hash length (SHA-256, SHA3-256 and BLAKE3 share 64 characters)

## [1.0.0] – 2026-12-14

### Added

- First release: MD5, SHA-1, SHA-256 and SHA-512 of a file
- File selection via dialog or drag and drop
- Comparison with an expected hash
- German and English user interface

[1.1.0]: https://github.com/AYMS-Digital/AYMS-Hash-Checker/releases/tag/v1.1.0
[1.0.0]: https://github.com/AYMS-Digital/AYMS-Hash-Checker/releases/tag/v1.0.0
