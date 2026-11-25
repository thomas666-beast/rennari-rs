# __NAME__

## Configure first

Edit server/server.yml and client/client.yml.
Replace CHANGE_ME with the same private random TOKEN_APP (32-256 ASCII letters,
numbers, periods, underscores, tildes or hyphens). No token exports are used.
Both peers must select the same serializer: msgpack or json.
Application messages, rooms and examples live in Rust code, not YAML.

## Run

From this workspace root, in separate terminals:

```sh
cargo run --bin server
cargo run --bin client
```

Help works before YAML is loaded:

```sh
cargo run --bin client -- --help
cargo run --bin server -- --help
```

Change the server address with `cargo run --bin server -- --listen 127.0.0.1:4000`
and update the client URL to match.

## Where to develop

- server/src/main.rs: load configuration and serve /ws.
- server/src/auth.rs: application access and user authentication.
- server/src/events/mod.rs: lifecycle hooks and application events.
- client/src/main.rs: configuration and connection lifecycle.
- client/src/events.rs: received events and example sends after connection.
- config.rs in each member: shared-style YAML loading and validation.

The examples send ping and whoami and receive pong and reply. Replace them.
An optional join_room example is commented in the server events code.
Authorize room access before joining or broadcasting private data.
Handlers returning Some(value) send an automatic reply; None suppresses it.

There is no demonstration timer. Ctrl+C disconnects the client. The supplied
core client has no public disconnect notification: the starter can remain
waiting for Ctrl+C if the remote server closes. It does not automatically
reconnect, resume, or generate heartbeats.

## Authentication and secrets

TOKEN_APP is sent as X-Rennari-App-Token and checked before upgrade. The demo
user identity must be replaced with real user authentication in auth code.
A shared credential proves possession, not software origin or user identity.
Do not embed this secret in public browser JavaScript or untrusted clients.
Use TLS before sending secrets over non-local networks. The current crate's
TLS backend features must be configured and tested before relying on wss://.
Generated YAML is created owner-only on Unix and ignored by Git; non-Unix
permissions depend on your platform. Never publish the credential files.

## Configuration path

Paths use CARGO_MANIFEST_DIR embedded at compilation. Launching from another
working directory works as long as that source project/configuration remains
at its compiled location. These starters do not provide a relocatable binary
configuration search path; adapt it before deployment.

## Interoperability

The frame envelope remains e/d/id/o/n and both encodings use binary WebSocket
messages. Rust and Perl applications must use matching event registrations,
serializer, endpoint and authentication policy. The original Perl generator's
Bearer-token policy differs from this YAML/TOKEN_APP starter.
Recovery and error semantics are not identical across implementations.
See the update's compatibility notes before making delivery guarantees.
