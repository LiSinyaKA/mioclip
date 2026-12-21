# Changelog

All notable changes to MioClip will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.3.0] - 2026-12-21

### Added
- Iconify online icon search and `iconify:<prefix>:<name>` icon support with local disk caching and automatic mirror fallback.
- Whole-app UI scale dropdown (`100%`–`150%`) in General settings (stored per device) and a `48px` Extra Large toolbar size preset.
- Bilingual GitHub issue templates for bug reports, feature requests, app compatibility, extension requests, and extension submissions.

### Changed
- Moved toolbar size and position offsets (`bar size`, `bar offset`, `bar offset x`) to per-device local storage (`local/locals.json`), with automatic one-time migration from `v0.2.0` and earlier.

### Fixed
- Pure submenu containers without explicit `requirements` (such as Snippets) now appear properly on empty editable inputs.
- Async script and module actions now display a loading spinner while running, and long-text result bubbles no longer clip bottom rounded corners.
- Fixed online icon picker search stalling after switching collections on a failed lookup.
- Fixed a clipboard polling race in terminal auto-copy capture (`read_auto_copy`) where staged writes could abort early.
- Fixed `mioclip.sleep()` in JavaScript extensions measuring duration from script start instead of the call site.

## [0.2.0] - 2026-12-20

### Added
- PopClip workflow parity: static and dynamic submenus (collapsed, auto-unwrap, and flat modes), nested extension folders, `CF_HTML` support, snippet installer, built-in Cut action, and click feedback and tooltip speed presets.
- Toolbar display size presets, hover-stay submenus, 150 DIP away auto-dismiss, keyboard dismiss, and a dedicated Trigger & Position settings tab.

### Changed
- Upgraded to NSH `0.10.1`, streamlined folder and separator creation near selection with keyboard undo/redo sorting, and increased result bubble font size to 14px.
