# Changelog

All notable changes to **FP Manager** will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [1.1.0] - 2026-12-01

### Added
- Built-in **English / Simplified Chinese** UI language switching (instant one-click toggle in the sidebar footer and Settings drawer, persisted in `store.json`).
- Synchronized localization for window title, system tray tooltip & menu items, desktop shortcut descriptions, and key backend error messages.

## [1.0.0] - 2026-12-01

### Added
- Windows desktop manager for [`adryfish/fingerprint-chromium`](https://github.com/adryfish/fingerprint-chromium) built with Tauri 2 (Rust) and Vue 3 + TypeScript.
- Profile lifecycle management: launch detached instances, switch to running windows, graceful close (`WM_CLOSE`), and confirmed force-kill fallback.
- Strict conflict protection: unique fingerprint seeds, unique `--user-data-dir` paths, and foreign-process detection before launch.
- Group sidebar, running-only filter, sortable columns (status, name, seed, last launched), instant search (`Ctrl+F`), and live CLI command preview.
- Per-field input history with individual removal for language, Accept-Language, timezone, proxy, platform version, and brand version.
- Migration tools: `.bat` / `.cmd` script importer (UTF-8 & GBK), orphan Chromium profile directory adoption (`profile-<seed>` hint), and JSON backup export/import.
- Desktop `.lnk` shortcuts (`fp-manager.exe --launch <id>` headless launch mode) and system tray quick-launch menu.
- Atomic JSON store writes with corrupt-config read-only safeguard and Recycle Bin profile data deletion.
