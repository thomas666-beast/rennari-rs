# Installation

[Home](README.md)

## Work from the crate checkout

The distribution root contains Cargo.toml, src/lib.rs, src/main.rs, the four
library modules, templates/, tests/ and examples/.

Use a Rust toolchain that supports edition 2024 and the let-chain syntax in the
supplied source. If an older compiler rejects an `if let ... && ...` expression,
update the toolchain or rewrite that syntax before evaluating protocol behavior.

```sh
cargo check --all-targets
cargo test
cargo build --bin rennari
cargo run --bin rennari -- help
```

The root Cargo.toml in this package preserves your supplied dependencies and
example targets. Keep examples/app.rs and examples/client.rs in your checkout;
the manifest declares those paths. This package does not replace those files.

## Install the CLI locally

From the checkout:

```sh
cargo install --path .
rennari --version
rennari help
```

This does not assume a particular release has already been published.

## Root dependencies versus generated dependencies

The core crate does not load YAML. Its generator embeds templates as strings.
The generated application Cargo.toml files declare serde_yaml_ng for YAML,
serde for typed configuration, and subtle for the application-token comparison.
Do not add these to the core manifest solely because templates mention them.

## Package validation

```sh
cargo package --list
```

Verify that all template files referenced by include_str! are included before
publishing. Existing include/exclude rules and ignored or untracked files can
affect packaging; inspect the actual package rather than assuming all local
files will be included.
