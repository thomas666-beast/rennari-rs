# Rennari Rust YAML starter update

## Apply

Copy src/generator.rs, src/main.rs and src/protocol.rs into your existing
rennari 0.2.0 checkout. Merge the templates/ and tests/ folders. Existing
client.rs, server.rs, lib.rs and root Cargo.toml remain unchanged.
Older template files can remain; the new generator no longer references them.
Back up your changes first. This is an overlay, not a complete standalone crate.

The root manifest needs no new dependency: YAML::PP is Perl-only; the generated
Rust manifests declare serde_yaml_ng and subtle themselves.

## Check

```sh
cargo fmt
cargo test
cargo test --test starter_generator -- --include-ignored
```

The last command compiles both starters, checks credential-free help and checks
that an unconfigured client returns status 2. It may download dependencies.
New tests are additive; review older generator tests that expect old files,
chat workflows or exported credentials.

## Generate against this local checkout

```sh
cargo run --bin rennari -- generate lite demo --path .
cargo run --bin rennari -- generate app demo_app --path .
```

In a generated project, edit its two YAML files, then use separate terminals:

```sh
cargo run --bin server
cargo run --bin client
```

Lite files are server.yml and client.yml. Workspace files are server/server.yml
and client/client.yml. No tokens are exported. The default source is still the
registry; use --path during development so generated projects use this checkout.
--path and --git are now mutually exclusive, including repeated source flags.

## Configuration

Server YAML:

```yaml
TOKEN_APP: CHANGE_ME
serializer: msgpack
```

Client YAML:

```yaml
url: ws://127.0.0.1:3000/ws
TOKEN_APP: CHANGE_ME
serializer: msgpack
```

Replace CHANGE_ME with a private random 32-256 character value using ASCII
letters, digits or . _ ~ -. Match it on the server and all trusted clients.
The server checks X-Rennari-App-Token. User authentication is a separate,
clearly marked function returning the demo identity until you replace it.
No room/message/duration configuration or automatic demo shutdown is generated.

## What is included

- Complete generator and CLI replacements.
- All templates referenced by the generator.
- Lite: server/client binaries and a small YAML loader module.
- Workspace: explicit server auth/events modules and client events module.
- Client/server help before YAML loading; configuration errors exit 2.
- Owner-only YAML creation on Unix and Git ignore patterns.
- Optional commented room example and working ping/whoami examples.
- Map-only protocol decoder requiring the d field; digit-string id/offset
  acceptance within the existing signed 64-bit representation.
- Additive generator, framing and opt-in Perl exchange tests.

See COMPATIBILITY.md before claiming cross-language or recovery guarantees.

## Verification status

This overlay was generated from the source you supplied. Template references,
rendered manifest parsing and placeholder expansion were checked with Python.
No cargo or rustc executable was available in the preparation environment.
Rust compilation, the live Perl exchange, and client/server interoperability
have NOT been executed here. Run the commands above in your checkout.
