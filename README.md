# Rennari 0.2.0 — root manifest and documentation

This archive supplies the root Cargo.toml and a linked docs/ folder that were
missing from the previous update overlay.

## Apply

Copy these contents into your existing rennari Rust checkout. Keep your src/,
templates/, tests/ and examples/ files. Also apply the previous
rennari-rust-update.zip overlay if you have not already done so.

This is NOT a complete standalone crate archive and contains no replacement
client/server implementations. Cargo.toml preserves the manifest you supplied,
including the existing example targets.

Read docs/README.md for the user documentation.

## Verify after combining

```sh
cargo fmt --check
cargo check --all-targets
cargo test
cargo test --test starter_generator -- --include-ignored
```

Generated apps declare YAML and constant-time comparison dependencies in their
own manifests; those dependencies are not needed by the root generator crate.

No Rust toolchain was available when preparing this package. Do not interpret
manifest parsing or documentation checks as successful Rust compilation.
