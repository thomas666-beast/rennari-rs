# Server API reference

[Home](README.md)

## Options

| Field | Default |
| --- | --- |
| auth_cb | None |
| serializer | Serializer::Msgpack |
| max_bytes | 65536 |
| recovery | false |
| recovery_window_secs | 120 |
| mock | false |
| recovery_buffer_limit | 1000 frames per offline session |

Options::auth accepts Fn(&AuthInfo) -> Option<Value> and returns updated Options.
There is no recovery-byte-limit option in the supplied Rust code.

## Server construction and registration

Server::new(options) creates the default namespace. Builder registrations take
self and return Server:

- on(event, Handler): synchronous Fn(&Context, Value) -> Option<Value> in an Arc.
- on_async(event, closure): async closure accepting owned Context and Value.
- on_namespace_async(namespace, event, closure): namespace-specific async handler.
- on_connect(callback): Fn(&Context, &Value).
- on_disconnect(callback): Fn(&Context, &Value).
- on_error(callback): Fn(&Context, &str, &str), with kind and detail strings.

Builder handler registration uses try_lock and expects configuration before
serving. Do not rely on it as a concurrent runtime registration interface.

Async add_namespace and add_handler provide other registration paths;
add_handler accepts the synchronous Handler alias.

## Serving

- serve(address).await binds and serves /ws.
- router(self) consumes the server and returns an Axum Router.
- clone_router(&self) returns a router from a clone sharing server state.
- shutdown(&self).await queues closes, drains connections and clears sessions.

shutdown does not itself stop an externally running HTTP listener and does not
explicitly clear all namespace membership sets. Coordinate listener shutdown and
state lifetime deliberately.

## Context

Context contains shared server state, conn_id and namespace. It is cloneable;
namespace is captured for the frame, unlike Perl's mutable helper context.

| Method | Result |
| --- | --- |
| conn_id() | i64 |
| identity().await | Identity Value or Null if record absent |
| join(room).await | Unit |
| leave(room).await | Unit |
| rooms().await | Sorted Vec<String> |
| members_of(room).await | Sorted Vec<i64> |
| close(code).await | Queue close request |
| send_to_self(event, &value).await | bool |
| send_to(id, event, &value).await | bool |
| broadcast(event, &value).await | usize |
| broadcast_to_room(room, event, &value).await | usize |

Successful sends indicate queueing/buffering, not receipt or business completion.
Public state structs expose internals, but direct mutation can violate invariants;
prefer the public methods and keep application data separate.
