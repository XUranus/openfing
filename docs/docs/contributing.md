---
title: Contributing
sidebar_position: 20
---

# Contributing to OpenFing

Thank you for your interest in contributing to OpenFing! This guide helps you get started.

## Project Context

OpenFing is an open-source, cross-platform network scanner built with:

- **Rust workspace** — `crates/openfing-core` (core library) and `src-tauri` (Tauri v2 backend)
- **Shared frontend** — root `src/` (React 18 + TypeScript + Vite), used by both Desktop and Android
- **Android project** — `src-tauri/gen/android` (Tauri mobile + Kotlin `MainActivity` / `WifiHelper`)
- **Documentation** — `docs/` (Docusaurus)
- **License** — MIT

## Getting Started

### Fork and Clone

```bash
git clone https://github.com/<your-username>/openfing.git
cd openfing
git remote add upstream https://github.com/openfing/openfing.git
```

### Development Setup

Required tools:

- **Rust** (stable via [rustup](https://rustup.rs/))
- **Node.js** 18+ and npm
- **Tauri prerequisites** — see the [Tauri v2 guide](https://v2.tauri.app/start/prerequisites/)
- **Android (optional)** — Android SDK/NDK, Java 17+, `rustup target add aarch64-linux-android`

### Branch Naming

- `feat/short-description` — new features
- `fix/short-description` — bug fixes
- `docs/short-description` — documentation changes
- `refactor/short-description` — refactoring
- `test/short-description` — tests

## Project Structure

```
openfing/
├── crates/openfing-core/     # Core scanning, fingerprinting, network tools, storage
│   ├── data/oui.txt          # IEEE OUI vendor database
│   └── src/
│       ├── scanner/          # arp, icmp, port, tls_probe, mdns, upnp, ssdp, ...
│       ├── fingerprint/      # OUI, vendor inference, device classification
│       ├── network/          # monitor, speed, dns, traceroute, health, wifi, ...
│       ├── storage/          # SQLite database
│       ├── platform/         # interface + gateway helpers
│       ├── state.rs / settings.rs / monitor.rs / api/
├── src/                      # Shared React + TypeScript UI
│   ├── components/           # Shared components (AdaptiveSelect, IpAddress, ...)
│   ├── pages/                # 21 pages
│   ├── context/              # ScanContext
│   ├── i18n/locales/         # en, zh-CN, zh-TW, ja, ko
│   └── utils/platform.ts     # isAndroid detection
├── public/vendors/           # Packaged vendor logo assets
├── src-tauri/
│   ├── src/commands/         # Tauri command modules
│   ├── src/lib.rs            # Command registration, setup, JNI_OnLoad
│   └── gen/android/          # Android project (Kotlin + Gradle)
├── docs/                     # Docusaurus site
└── scripts/                  # Linux capability helpers
```

## Development Workflow

### Rust Core

```bash
cargo build -p openfing-core
cargo test -p openfing-core
```

### Desktop App

```bash
npm install
npx tauri dev      # Desktop development
npm run dev        # Vite frontend only
```

### Android App

```bash
npx tauri android build --apk
# Output: src-tauri/gen/android/app/build/outputs/apk/universal/release/
```

### Linting and Tests

```bash
# Rust
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test -p openfing-core

# Frontend
npx tsc --noEmit
npm test
npm run build
```

## Code Style

### Rust

- Standard `rustfmt` formatting.
- Clippy warnings are treated as errors (`-D warnings`).
- Keep platform-specific behavior behind `#[cfg(...)]` and prefer rootless fallbacks where possible.

### TypeScript / React

- Strict mode; write functional components with hooks.
- Prefer explicit typing; shared types live in `src/types.ts`.
- All user-facing text must go through `useTranslation()` / `t()` and be added to all 5 locale files.
- Use Lucide icons/components instead of emoji.

### Android (Kotlin)

- Keep JNI-called classes/methods covered by `proguard-rules.pro`.
- Avoid blocking the UI thread for scan/probe operations.

## Adding Features

### New Scanner Module

1. Add module under `crates/openfing-core/src/scanner/`.
2. Register it in `scanner/mod.rs`.
3. Wire results into `Scanner::full_scan` / `Scanner::scan_host` and `fingerprint` if relevant.

### New Tauri Command

1. Implement in the appropriate `src-tauri/src/commands/*.rs` module.
2. Register it in the `tauri::generate_handler![...]` list in `src-tauri/src/lib.rs`.
3. Add TypeScript types and tests/mocks in `src/__tests__/`.

### New Frontend Page

1. Create component in `src/pages/`.
2. Register route in `src/App.tsx`; add navigation item if user-facing.
3. Ensure translations exist in all locale files.
4. Consider Android responsive behavior (`isAndroid`, bottom nav, pull-to-refresh).

## Pull Request Process

1. Create a feature branch from `main`.
2. Add tests for new behavior or bug fixes.
3. Run all checks locally (`cargo fmt`, `clippy`, `cargo test`, `tsc`, `npm test`, `npm run build`).
4. Commit with a clear message and open a PR describing the change.
5. Respond to review feedback.

## Reporting Issues

Include a clear title, reproduction steps, expected vs actual behavior, platform/OS versions, and relevant logs or screenshots. For Android, include device model and Android version.

## License

OpenFing is licensed under the [MIT License](https://opensource.org/licenses/MIT). By contributing, you agree that your contributions will be licensed under the same MIT license.
