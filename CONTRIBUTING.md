# Contributing to FP Manager

Thank you for considering contributing to **FP Manager**!

## Development Setup (Windows)

### Prerequisites
- [Node.js](https://nodejs.org/) 20+
- [Rust](https://rustup.rs/) (stable toolchain)
- Visual Studio Build Tools with C++ desktop workload & Windows 10/11 SDK
- Microsoft Edge WebView2 Runtime (pre-installed on Windows 10/11)

### Commands
```bash
npm install
npm run build        # TypeScript check (vue-tsc) + Vite build
npx tauri dev        # Run in development mode
```

```bash
cd src-tauri
cargo test           # Run Rust unit tests
cargo clippy -- -D warnings
```

## Cross-Platform PRs Welcome

v1 targets Windows 10/11, while platform-specific logic is isolated in `src-tauri/src/launch.rs` and `src-tauri/src/shell.rs` (`mod platform`). Pull requests implementing macOS or Linux window focus, graceful close, and kernel version detection are very welcome.

## Guidelines
- Keep dependencies minimal; the frontend intentionally uses no UI component library.
- Run `npm run build`, `cargo test`, and `cargo clippy -- -D warnings` before opening a PR.
- Never commit personal paths, real account names, or real proxy credentials in tests or screenshots.
