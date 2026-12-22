# Contributing to Hidn

Use Windows x86-64, a stable MSVC Rust toolchain, rustfmt, Clippy, Visual Studio C++ Build Tools and a Windows SDK. Work from the repository root. Read [architecture](docs/architecture.md), [UIA measurements](docs/uia.md) and [testing](docs/testing.md).

Keep changes focused. CLI code lives in `crates/`. Keep code, CLI text, comments and documentation in English. Include the reason for the change, limitations, tests and reproducible steps. Never include personal configuration, profile data or logs containing site addresses.

Before submission run the following checks.

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --release --locked
```

Keep Cargo.lock synchronized. Use temporary files for HOSTS tests. Use only disposable profiles on an interactive test desktop for opt-in browser tests. Document each browser version, locale and partial outcome. Avoid recording real UIA trees or tab titles.

For distribution builds, follow the [packaging workflow](.github/workflows/release.yml). Remap local checkout and toolchain paths before compiling. Inspect the binary for machine-specific paths, verify the version and architecture, and compare the extracted executable with the original before distributing the checksums.

Report security problems through [the private process](SECURITY.md). Contributions are licensed under the [MIT license](LICENSE).
