# Configuration

[Home](README.md)

## Keep YAML focused

Server configuration contains TOKEN_APP and serializer. Client configuration
adds url. Example messages, rooms and timers belong in Rust application code.

The revised loader uses a typed Config with deny_unknown_fields. Unknown YAML
keys are rejected instead of silently ignored. Adding a new setting requires
updating the type, validation, and constructor wiring.

serializer is msgpack or json and must match on both sides. There is no automatic
serializer negotiation. Both serializers are carried in binary WebSocket messages.

## Paths

The starter builds its YAML path with env!("CARGO_MANIFEST_DIR"). This is a
compile-time source directory. It avoids dependence on the launch directory,
but does not create relocatable configuration discovery.

Moving only the compiled binary to a new machine will not move its expected
YAML path. Add a runtime --config option or explicit deployment path policy
before packaging a relocatable application.

## Listen address

The server defaults to 127.0.0.1:3000. To change it:

```sh
cargo run --bin server -- --listen 127.0.0.1:4000
```

Update client.yml to match. The starter does not read listen from YAML.

## Private files

Generated YAML files use owner-only creation permissions on Unix; other
platforms depend on their filesystem access-control behavior. The generated
.gitignore excludes server.yml and client.yml, including nested files.

Git ignore rules do not erase a credential already committed. Rotate disclosed
credentials. Configuration is loaded on startup; changing YAML does not
implement live rotation or revoke active sockets.

## TLS

The url validator accepts ws:// and wss://. That does not enable a TLS backend.
The supplied root tokio-tungstenite dependency does not explicitly select one;
configure the backend and trust policy, then test wss:// before deployment.
