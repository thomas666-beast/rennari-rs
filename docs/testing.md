# Testing

[Home](README.md)

## Standard checks

```sh
cargo fmt --check
cargo check --all-targets
cargo test
```

## Generated project tests

The previous code update adds tests/starter_generator.rs:

```sh
cargo test --test starter_generator
cargo test --test starter_generator -- --include-ignored
```

The ignored test compiles both generated project styles, checks help without
credentials, and checks the unconfigured-client status. It can fetch dependencies.
This is not a replacement for real socket integration tests.

## Perl framing exchange

The previous update adds tests/perl_live.rs:

```sh
RENNARI_PERL_LIB=/absolute/path/to/perl-project/lib cargo test --test perl_live -- --ignored
```

This test-only variable selects a module path; it is not an auth token export.
The test sends Rust-encoded data through Perl decode/encode and back to Rust
for JSON and MessagePack. It does not test handshake, rooms, namespace timing
or recovery over a network.

## End-to-end test matrix to add

- Both generated project styles with both serializers.
- Missing/wrong TOKEN_APP rejected before acceptance.
- Your real user authentication and room authorization policy.
- Rust client to Perl server and Perl client to Rust server.
- Handler error/panic behavior, malformed envelopes and message-size limits.
- Room joins/leaves, namespace separation and recipient authorization.
- Ack loss, retries, duplicate operation protection and disconnect cancellation.
- Recovery expiry, frame overflow, identity changes and process restarts.
- Client writer/reader shutdown, remote close and slow-consumer resource use.

The supplied source's client task lifecycle needs dedicated attention; neither
this documentation nor the starter update establishes that every task exits
promptly on remote closure.

## Validation status

No Rust toolchain was available during artifact preparation. Manifest structure
and documentation links were checked with Python; Rust compilation and live
interoperability tests must be executed in your environment before release.
