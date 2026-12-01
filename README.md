# FP Manager

<p align="center">
  <strong>A lightweight Windows desktop manager for <a href="https://github.com/adryfish/fingerprint-chromium">fingerprint-chromium</a> browser environments.</strong>
</p>

<p align="center">
  English | <a href="./README.zh-CN.md">简体中文</a>
</p>

---

**FP Manager** replaces fragile, hand-maintained `.bat` launcher scripts with a fast native desktop UI built on **Tauri 2 (Rust)** and **Vue 3 + TypeScript** (zero external UI library). Manage every profile's fingerprint seed, `--user-data-dir`, proxy, locale, and timezone in one place—launch, focus, close, back up, and organize profiles cleanly.

<!-- Uncomment after adding sanitized screenshots in docs/images/ (see docs/images/README.md):
![FP Manager main window](./docs/images/main-list.png)
-->

## Why FP Manager?

You might notice that Chromium already has a built-in profile switcher in the top-right corner ("Add Profile"). **Why not just use that?**

- **Process-wide flags**: In `adryfish/fingerprint-chromium`, flags such as `--fingerprint`, `--fingerprint-platform`, `--timezone`, `--lang`, and `--proxy-server` apply at the **main browser process level**.
- **Shared process conflict**: Chromium's built-in profiles under the same `--user-data-dir` share one browser process and `Local State`. Launching a second profile with different fingerprint or proxy flags silently ignores the new arguments if the main process is already running.
- **True isolation**: Each environment needs its own `--user-data-dir`, its own unique `--fingerprint` seed, and an isolated browser process. FP Manager enforces these invariants automatically—refusing duplicate seeds/directories and refusing to launch when a data directory is already held by another executable.

> [!TIP]
> Avoid clicking Chromium's built-in **Add Profile** inside a browser window launched by FP Manager. Create a new environment in FP Manager instead so every profile stays strictly isolated.

## Features

- **Unified Profile Table**: Live process status (`Running` / `Foreign` / `Stopped` with PID), seed, platform/language/timezone, proxy, last launched time, group sidebar, running-only filter, instant search (`Ctrl+F`), and column sorting.
- **Safe Launch Guardrails**: Verifies the kernel executable exists, prevents duplicate seeds or shared data directories, brings running windows to the foreground, and blocks launches when a directory is occupied by another executable (`Foreign`).
- **Graceful & Force Close**: Sends `WM_CLOSE` to browser windows for clean session flushing, plus a confirmed **Force Kill** fallback for hung or background-stuck instances (verified against `--user-data-dir` to prevent PID reuse accidents).
- **Per-Field Input History**: Quick-pick recent saved values for language, `Accept-Language`, timezone, proxy, platform version, and brand version, with single-item deletion (`×`) that never modifies existing profiles.
- **Effortless Migration & Backup**:
  - **Import `.bat` / `.cmd`**: Parses existing launcher scripts (UTF-8 & GBK), skips comments (`rem`/`::`) and shell redirections, expands `%~dp0`/`%ENV%`, and preserves unrecognized flags under extra args.
  - **Adopt Orphan Directories**: Automatically detects unregistered Chromium directories under your profiles root and reuses `<seed>` from `profile-<seed>` folder names.
  - **JSON Export / Import**: Back up and restore profiles, defaults, and input history across machines with automatic conflict checking.
- **Desktop Shortcuts & System Tray**:
  - Create Windows `.lnk` desktop shortcuts invoking `fp-manager.exe --launch <profile-id>` (when the manager is closed, launches the browser directly and exits without staying resident).
  - Close to system tray with a quick-launch tray menu.
- **Resilient Local Storage**: Atomic temp-file-then-rename writes to `store.json`; if a config file is corrupted, FP Manager enters read-only protection so your file is never overwritten.
- **Bilingual UI (English / 简体中文)**: Switch display language in one click from the sidebar footer or Settings—automatically updating the UI, window title, and system tray menu.

## Requirements & Installation

### System Requirements
- **OS**: Windows 10 / Windows 11 (x64) *(v1 focuses on Windows; platform-specific code is isolated for future macOS/Linux PRs)*
- **WebView2 Runtime**: Pre-installed on Windows 11 and modern Windows 10
- **Browser Kernel**: [`adryfish/fingerprint-chromium`](https://github.com/adryfish/fingerprint-chromium/releases) *(not bundled — download separately)*

### Quick Start
1. Download the latest release from [GitHub Releases](https://github.com/WyattUp/fp-manager/releases):
   - **Installer**: `FP Manager_<version>_x64-setup.exe` (NSIS installer), or
   - **Portable**: `fp-manager-<version>-windows-x64-portable.zip` (unzip and run `fp-manager.exe`).
2. Download and extract a Windows build of [`adryfish/fingerprint-chromium`](https://github.com/adryfish/fingerprint-chromium/releases) to a stable folder (e.g., `C:\Tools\fingerprint-chromium\`).
3. Open **FP Manager** → **Settings (`Ctrl+,`)** → select `chrome.exe` inside your extracted kernel folder.
4. Click **New Profile (`Ctrl+N`)** or **Import `.bat`** to get started.

## Upgrading the Kernel

1. Close all running browser environments.
2. Download the new `fingerprint-chromium` release and extract it over your existing kernel folder (keeping the same `chrome.exe` path).
3. Reopen FP Manager—the sidebar automatically reads the updated Chromium version from the folder's `.manifest` file.

## Data Locations

| Item | Default Path |
| --- | --- |
| App config & profile list | `%APPDATA%\app.fpmanager\store.json` |
| Profile data directories | `%LOCALAPPDATA%\fingerprint-chromium\profile-<seed>` |

## Keyboard Shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl + F` | Focus search bar |
| `Ctrl + N` | New profile |
| `Ctrl + ,` | Open settings |
| `Ctrl + S` | Save inside profile editor / settings drawer |
| `Esc` | Clear search or close active drawer/dialog |

## Building from Source

Prerequisites: [Node.js](https://nodejs.org/) 20+, [Rust](https://rustup.rs/) stable, Visual Studio Build Tools (C++ workload + Windows SDK).

```powershell
npm install
npm run build                  # Type check (vue-tsc) + Vite frontend build
npx tauri dev                  # Run in dev mode
npx tauri build                # Build NSIS installer + release executable
cd src-tauri; cargo test       # Run Rust unit tests
```

## Disclaimer & License

- **Independent Project**: FP Manager is an independent third-party desktop utility and is **not affiliated with or endorsed by** `adryfish/fingerprint-chromium`, `ungoogled-chromium`, or the Chromium Authors.
- **No Bundled Kernel**: This repository contains only the launcher/manager application. Users download and manage the browser binary directly from upstream releases.
- **License**: Released under the [MIT License](./LICENSE).
