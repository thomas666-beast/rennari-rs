# rennari-rs

**Rust server and client for the Rennari real-time protocol.** Events, namespaces, rooms, acknowledgements and session recovery over WebSocket, wire-compatible with the Perl and Node implementations.

[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
![Rust 1.88+](https://img.shields.io/badge/rust-1.88%2B-orange.svg)

## Highlights

- **Server and client in one crate.** The server is built on `axum`, the client on `tokio-tungstenite`.
- **Events with acknowledgements.** Send an event and await the reply, with automatic retries that reuse the same id.
- **Namespaces and rooms.** Join rooms, broadcast to a room or to a whole namespace.
- **Session recovery.** A dropped client resumes its session and receives the frames it missed, within a configurable window.
- **MessagePack or JSON frames.** MessagePack is the default. Frames are limited to 64 KiB by default.
- **Secure by default.** A shared app token, a constant-time comparison, an Origin check and a login gate that runs before any handler.
- **Project generator.** `rennari generate` creates a ready-to-run server and client with private YAML configuration.

## Quick start

Install the generator, create a project and run it:

```sh
cargo install --git https://github.com/thomas666-beast/rennari-rs

rennari generate lite_app my_chat
cd my_chat
```

Open `server.yml` and `client.yml` and set the same private `TOKEN_APP` value in both. Use a random string of 32 to 256 characters from `A-Za-z0-9._~-`. Then start the two sides in separate terminals:

```sh
cargo run --bin server
cargo run --bin client
```

No environment variables or command-line tokens are needed. The generated YAML files are created readable by you only.

## Use it as a library

```toml
[dependencies]
rennari = "0.3"
tokio = { version = "1", features = ["full"] }
serde_json = "1"
```

### Server

```rust
use rennari::{Options, Server};
use serde_json::json;

#[tokio::main]
async fn main() -> std::io::Result<()> {
    // Load the token from a private config file. Never put it in the URL,
    // an environment variable or a command-line argument.
    let token = load_token_from_private_config();

    let options = Options::default().app_token(token);

    Server::new(options)
        .on_async("chat", |ctx, payload| async move {
            ctx.broadcast("chat", &payload).await;
            Some(json!({ "ok": true }))
        })
        .serve("127.0.0.1:8080")
        .await
}
```

The server listens on `/ws`. Register every handler before calling `serve`. A handler returns `Some(value)` to send a `reply` frame, or `None` to send nothing. When the client asked for an acknowledgement, the server sends it after the handler finishes.

### Client

```rust
use rennari::{Client, ClientOptions};
use serde_json::json;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let token = load_token_from_private_config();

    let options = ClientOptions {
        extra_headers: vec![("X-Rennari-App-Token".into(), token)],
        ..Default::default()
    };

    let mut client = Client::new("ws://127.0.0.1:8080/ws", options);

    client.on_fn("chat", |payload| println!("chat: {payload}")).await;
    client.connect().await?;

    client.emit("chat", json!({ "text": "hello" })).await?;
    let reply = client.emit_with_ack("chat", json!({ "text": "ack me" })).await?;
    println!("acknowledged: {reply}");

    client.disconnect().await;
    Ok(())
}
```

## Authentication

Every connection passes two layers, in this order, before any handler can run.

1. **App token (required).** A shared secret of 32 to 256 characters from `A-Za-z0-9._~-`. The server refuses to start without one unless `Options.mock` is enabled, which is for local development only.
2. **Your callback (optional).** `Options::auth` runs after the app token is accepted. It receives the path, query, lowercase headers, the bearer `token` and the other `auth` fields, and returns the connection identity or `None` to refuse.

How the app token travels depends on the client:

| Client | How it sends the app token |
| --- | --- |
| Native (Rust, Node.js, Perl) | `X-Rennari-App-Token` header during the handshake. It is the raw token, not a Bearer token. |
| Browser | First message: an `auth` frame whose data holds `app_token`, and optionally `token` and other fields. Browsers cannot set custom headers. |

A failed login closes the socket with code 4001 and no handler runs. If the first frame does not arrive within `auth_timeout` (5 seconds by default), the connection is closed with 4001 too.

### Serving browsers

- **Use JSON.** Browser clients must use the JSON serializer, so set `serializer: Serializer::Json` on the server. A server uses one serializer for all of its connections.
- **Restrict origins.** Set `allowed_origins`. A request from any other origin is refused with HTTP 403.
- **Use TLS.** Put the server behind a proxy that terminates TLS, and have browsers connect with `wss://`.

```rust
use rennari::{Options, Serializer, Server};

let mut options = Options::default()
    .app_token(token)
    .allowed_origins(["https://app.example.com"]);
options.serializer = Serializer::Json;

let server = Server::new(options);
```

## Namespaces, rooms and recovery

```rust
server.on_namespace_async("/chat", "say", |ctx, payload| async move {
    ctx.join("lobby").await;
    ctx.broadcast_to_room("lobby", "say", &payload).await;
    None
})
```

Clients join a namespace with `client.on_namespace("/chat", ...)` before `connect`. The `Context` passed to a handler can join and leave rooms, list members, send to one connection, broadcast, read the connection identity and close it.

Recovery is off by default. Set `recovery: true` to give each connection a session id. When a connection drops, the server keeps the session for `recovery_window_secs` (120 by default) and buffers up to `recovery_buffer_limit` frames (1000 by default). A client that resumes gets the missed frames. If the buffer overflows, the session is discarded.

## Project generator

```sh
rennari generate lite_app [NAME] [--path DIR | --git URL]
rennari generate app      [NAME] [--path DIR | --git URL]
```

| Kind | What it creates |
| --- | --- |
| `lite_app` (alias `lite`) | One crate with readable `server` and `client` binaries. Default name `rennari_lite`. |
| `app` | A Cargo workspace with separate server and client crates, one module per event, and an auth module. Default name `rennari_app`. |

Both kinds use private YAML files for configuration and a matching `TOKEN_APP` in the server and client. The generator never overwrites an existing folder, never accepts a token on the command line and removes everything it wrote if a step fails.

By default the generated project depends on the published `rennari` crate. Use `--path` to depend on a local checkout or `--git` for a repository.

## Close codes

| Code | Meaning |
| --- | --- |
| 1001 | Server shutting down |
| 4001 | Authentication failed |
| 4002 | Bad frame |
| 4003 | Unknown event |
| 4004 | Handler error |
| 4005 | Unknown namespace |
| 4006 | Recovery is disabled |

## Documentation

Start with the [documentation index](docs/README.md). It covers installation, a quick start, the API, authentication, configuration, events, rooms and namespaces, delivery and recovery, the wire protocol, deployment, testing and troubleshooting.

Compatibility with the other implementations is described in [COMPATIBILITY.md](COMPATIBILITY.md).

## Development

```sh
cargo fmt --check
cargo check --all-targets
cargo test
cargo test --test starter_generator -- --include-ignored
```

The last command builds the generated projects, so it is slow and needs network access to fetch dependencies.

## License

MIT. See [LICENSE](LICENSE).
