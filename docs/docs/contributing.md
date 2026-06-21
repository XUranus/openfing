---
title: Contributing
sidebar_position: 20
---

# Contributing to OpenFing

Thank you for your interest in contributing to OpenFing! This guide will help you get started with the development process.

## Project Context

OpenFing is an open-source, cross-platform network scanner built with a monorepo architecture:

- **Rust workspace** -- `crates/openfing-core`, `crates/openfing-ffi`, `apps/desktop/src-tauri`
- **Desktop app** (`apps/desktop`) -- Tauri v2 + React + TypeScript
- **Mobile app** (`apps/mobile`) -- Flutter 3
- **CI** -- GitHub Actions (`rust-test` -> `desktop-build` + `flutter-test`)
- **License** -- MIT

## Getting Started

### Fork and Clone

1. Fork the repository on GitHub.
2. Clone your fork locally:

```bash
git clone https://github.com/<your-username>/openfing.git
cd openfing
```

3. Add the upstream remote:

```bash
git remote add upstream https://github.com/openfing/openfing.git
```

### Development Setup

Make sure you have the following tools installed:

- **Rust** (stable toolchain via [rustup](https://rustup.rs/))
- **Node.js** (v18+) and npm
- **Flutter** (3.x)
- **Tauri prerequisites** -- see the [Tauri v2 guide](https://v2.tauri.app/start/prerequisites/) for your platform

### Branch Naming Conventions

Use descriptive branch names with a type prefix:

- `feat/short-description` -- new features
- `fix/short-description` -- bug fixes
- `docs/short-description` -- documentation changes
- `refactor/short-description` -- code refactoring
- `test/short-description` -- adding or updating tests

## Project Structure

```
openfing/
├── crates/
│   ├── openfing-core/        # Core scanning and networking logic (Rust)
│   │   ├── src/scanner/      # Network scanning modules
│   │   ├── src/network/      # Network tools (monitor, DNS, bandwidth, etc.)
│   │   └── src/fingerprint/  # Device fingerprinting and OUI lookup
│   └── openfing-ffi/         # FFI bridge for Flutter
├── apps/
│   ├── desktop/              # Tauri v2 desktop app
│   │   ├── src/              # React + TypeScript frontend
│   │   │   ├── pages/        # Page components
│   │   │   └── context/      # React contexts
│   │   └── src-tauri/        # Tauri Rust backend
│   │       └── src/commands/ # Tauri command handlers
│   └── mobile/               # Flutter mobile app
│       └── lib/              # Dart source code
└── docs/                     # Documentation site
```

## Development Workflow

### Rust Core

Build and test the core library:

```bash
cargo build -p openfing-core
cargo test --workspace
```

### Desktop App

Install dependencies and start the dev server:

```bash
cd apps/desktop
npm install
npm run dev
```

### Mobile App

Install dependencies and run on a connected device or emulator:

```bash
cd apps/mobile
flutter pub get
flutter run
```

### Linting

Run all linters before committing:

```bash
# Rust
cargo clippy --workspace -- -D warnings
cargo fmt --all --check

# TypeScript
cd apps/desktop
npx tsc --noEmit

# Dart
cd apps/mobile
flutter analyze
```

## Code Style

### Rust

- Follow standard `rustfmt` formatting.
- Clippy warnings are treated as errors in CI -- fix all warnings before submitting.

### TypeScript

- Use strict mode (`strict: true` in `tsconfig.json`).
- Write React functional components with hooks.
- Prefer explicit typing over `any`.

### Dart

- Follow the `flutter_lints` rules defined in `analysis_options.yaml`.
- Use `dart format` to auto-format before committing.

## Pull Request Process

1. **Create a feature branch** from `main`:

```bash
git checkout -b feat/my-new-feature
```

2. **Write tests** for any new functionality or bug fixes.
3. **Run linters and tests** locally to verify your changes:

```bash
cargo test --workspace
cargo clippy --workspace -- -D warnings
cargo fmt --all --check
cd apps/desktop && npx tsc --noEmit
```

4. **Commit with a clear message** describing the change.
5. **Push your branch** and open a pull request against `main`.
6. **Describe your changes** in the PR body -- what was changed, why, and any relevant context.
7. **Ensure CI passes** -- the pipeline runs `rust-test`, `desktop-build`, and `flutter-test`.
8. **Respond to review feedback** and make any requested changes.

## Adding New Features

### New Scanner Module

Add a new module under `crates/openfing-core/src/scanner/`:

1. Create your module file (e.g., `my_scanner.rs`).
2. Register it in `crates/openfing-core/src/scanner/mod.rs`.
3. Add any necessary dependencies to `crates/openfing-core/Cargo.toml`.

### New Network Tool

Add a new module under `crates/openfing-core/src/network/`:

1. Create your module file (e.g., `my_tool.rs`).
2. Register it in `crates/openfing-core/src/network/mod.rs`.

### New Desktop Page

1. Create a new page component in `apps/desktop/src/pages/` (e.g., `MyPage.tsx`).
2. Register the route in `apps/desktop/src/App.tsx`.

### New Tauri Command

1. Add your command handler in `apps/desktop/src-tauri/src/commands/` (e.g., `scanner.rs`).
2. Register the command in `apps/desktop/src-tauri/src/main.rs`.
3. Export it from `apps/desktop/src-tauri/src/commands/mod.rs`.

## Reporting Issues

### Bug Reports

When reporting a bug, please include:

- A clear and descriptive title
- Steps to reproduce the issue
- Expected behavior vs. actual behavior
- Your environment (OS, Rust version, Node version, etc.)
- Relevant logs or screenshots

### Feature Requests

When requesting a feature, please include:

- A clear description of the feature and the problem it solves
- Any proposed implementation details
- Whether you are willing to contribute the feature yourself

## License

OpenFing is licensed under the [MIT License](https://opensource.org/licenses/MIT). By contributing, you agree that your contributions will be licensed under the same MIT license.
