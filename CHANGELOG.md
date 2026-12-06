# Changelog

All notable changes to LumaCast are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.1] - 2026-12-06

### Changed

- Windows installation now ships one bilingual NSIS executable per edition, with English and Simplified Chinese installer UI.
- Release artifacts are flattened into `artifacts/` with one full-edition and one Lite-edition installer.
- Updater manifests, signature verification, CI docs, and release docs now use the flattened artifact layout.

### Added

- Open-source contribution, security, governance, support, and release documentation.
- Automated dependency updates, dependency review, CodeQL, and license checks in CI.

## [0.1.0] - 2026-12-06

### Added

- Initial public release.
- DLNA/UPnP renderer with SSDP discovery, AVTransport, RenderingControl, and ConnectionManager services.
- Full and Lite editions; the full edition bundles mpv.
- Browser receiver with HLS support and progress synchronization.
- Plugin system for event subscriptions and player adapters, with trust fingerprints.
- Tauri tray integration, autostart, start-minimized, global shortcut, and themed settings.
- Cross-language contracts, architecture checks, Rust tests, and Vitest tests.

### Notes

- Windows 11 x64 is the first supported target.
- See `docs/release-notes/v0.1.0.md` for the original release notes.

[Unreleased]: https://github.com/lo0kie/lumacast/compare/v0.1.1...HEAD
[0.1.1]: https://github.com/lo0kie/lumacast/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/lo0kie/lumacast/releases/tag/v0.1.0
