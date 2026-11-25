# Project structure

[Home](README.md)

## Lite

```text
demo/
  Cargo.toml
  README.md
  .gitignore
  server.yml
  client.yml
  src/config.rs
  src/bin/server.rs
  src/bin/client.rs
```

The server binary contains small auth and events modules inline. The client
binary contains incoming event handlers and the connected example inline.
The separate config module avoids duplicating the YAML loader.

## Modular application

```text
demo_app/
  Cargo.toml
  README.md
  .gitignore
  server/
    Cargo.toml
    server.yml
    src/main.rs
    src/config.rs
    src/auth.rs
    src/events/mod.rs
  client/
    Cargo.toml
    client.yml
    src/main.rs
    src/config.rs
    src/events.rs
```

The workspace root lists server and client members. Each member declares an
explicit server or client binary target.

| Task | File |
| --- | --- |
| User authentication | server/src/auth.rs |
| Server events and lifecycle hooks | server/src/events/mod.rs |
| Server startup | server/src/main.rs |
| Client received events and initial sends | client/src/events.rs |
| Client connection lifecycle | client/src/main.rs |
| YAML validation | config.rs in each member |

Add ordinary on_async/on_fn/emit calls first. Split event groups into additional
modules only when it improves readability. Domain services can stay separate
from transport handlers without introducing another event framework.

## Generator behavior

```sh
rennari generate lite [NAME] [--path DIR | --git URL]
rennari generate app [NAME] [--path DIR | --git URL]
```

Defaults are rennari_lite and rennari_app. Names begin with a lowercase ASCII
letter and contain lowercase letters, digits, hyphens or underscores, at most
64 characters, excluding reserved names in generator.rs.

The revised CLI rejects repeated or mixed source flags. Without either flag,
it uses the registry dependency at the crate version. Existing destinations
are refused, not merged or overwritten.
