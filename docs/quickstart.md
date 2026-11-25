# Quick start

[Home](README.md)

## Generate from your local checkout

```sh
cargo run --bin rennari -- generate lite demo --path .
cd demo
```

Using --path ensures the starter uses your local implementation rather than a
registry version. The generator also accepts lite_app as an alias for lite.

## Configure

server.yml:

```yaml
TOKEN_APP: CHANGE_ME
serializer: msgpack
```

client.yml:

```yaml
url: ws://127.0.0.1:3000/ws
TOKEN_APP: CHANGE_ME
serializer: msgpack
```

Replace CHANGE_ME with the same private random token in both files: 32–256 ASCII
letters, digits, periods, underscores, tildes or hyphens. Do not use a published
example credential. No token exports are required.

## Run in separate terminals

From the generated project root:

```sh
cargo run --bin server
```

```sh
cargo run --bin client
```

The client sends ping and whoami, then prints pong and reply. It waits for Ctrl+C;
there is no automatic demonstration timeout.

The supplied core client has no public disconnect notification, so this starter
may keep waiting for Ctrl+C after a remote disconnection. Do not interpret the
waiting process as evidence of an active connection.

## Help

```sh
cargo run --bin client -- --help
cargo run --bin server -- --help
```

Help is processed before YAML loading. An unconfigured client reports TOKEN_APP
and exits with code 2.

## Modular starter

From the crate checkout:

```sh
cargo run --bin rennari -- generate app demo_app --path .
cd demo_app
```

Edit server/server.yml and client/client.yml. The same cargo run --bin server
and cargo run --bin client commands work from the workspace root.

Next: [Project structure](project-structure.md).
