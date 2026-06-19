# Contributing to OpenFing

Thank you for your interest in contributing! Here's how to get started.

## Development Setup

1. Clone the repository
2. Install Rust, Node.js, and Flutter
3. See [README.md](README.md) for platform-specific setup

## Project Layout

- `crates/openfing-core/` — Rust core scanning library (the engine)
- `crates/openfing-ffi/` — C-ABI FFI bindings for Flutter
- `apps/desktop/` — Tauri v2 + React desktop app
- `apps/mobile/` — Flutter mobile app

## Code Style

### Rust
- Run `cargo fmt` before committing
- Run `cargo clippy -- -D warnings` and fix all warnings
- Add doc comments for public APIs

### TypeScript (Desktop Frontend)
- Use Prettier for formatting
- Use ESLint for linting
- Prefer functional components with hooks

### Dart (Mobile)
- Run `dart format` before committing
- Run `flutter analyze` and fix all issues

## Pull Request Process

1. Create a feature branch from `main`
2. Make your changes
3. Ensure all tests pass (`cargo test`, `flutter test`)
4. Update documentation if needed
5. Submit a PR with a clear description

## Reporting Issues

- Use GitHub Issues
- Include your OS, Rust version, and steps to reproduce
- For scan-related issues, include the network configuration

## Areas Where Help is Needed

- [ ] Windows-specific testing
- [ ] iOS testing and permissions handling
- [ ] Device fingerprint database expansion
- [ ] UI/UX design improvements
- [ ] Translations (i18n)
- [ ] Documentation
