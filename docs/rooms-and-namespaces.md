# Rooms and namespaces

[Home](README.md)

## Namespaces

A namespace has its own handlers, members and rooms. The default is /.

Server registration before serving:

```rust
let server = server.on_namespace_async("/chat", "message", |ctx, payload| async move {
    ctx.send_to_self("received", &payload).await;
    None
});
```

Client registration before connecting:

```rust
client.on_namespace("/chat", "received", std::sync::Arc::new(|payload| {
    println!("{payload}");
})).await;
```

After connection:

```rust
client.emit_namespace("/chat", "message", serde_json::json!({"text": "hello"})).await?;
```

The client requests joins for named namespaces already present in its handler
map when connecting. Merely emitting to a namespace does not join it. Adding a
namespace handler after connect does not automatically request a join.

There is no public namespace-ready callback. Join controls are queued before
connect returns, but the client does not wait for rennari_nsp_ok. Application
namespace authorization is not supplied by registration.

## Rooms

Within an async handler, after validating the room name and user permission:

```rust
ctx.join("lobby").await;
ctx.broadcast_to_room("lobby", "chat", &serde_json::json!({"text": "hello"})).await;
ctx.leave("lobby").await;
```

The literal room/message here is editable example code, not YAML configuration.
The core join method does not impose a naming/length policy; validate untrusted
room input yourself and bound resource use.

## Inspection and sending

```rust
let room_names = ctx.rooms().await;
let connection_ids = ctx.members_of("lobby").await;
ctx.send_to_self("notice", &serde_json::json!({"ok": true})).await;
ctx.broadcast("notice", &serde_json::json!({"ok": true})).await;
```

rooms and members_of return sorted vectors. Connection ids are transient
process-local ids, not authenticated user ids. Room/namespace broadcasts include
the sender if the sender belongs to the target group.

send_to takes a connection id and uses the context's namespace tag. It does not
automatically check recipient membership or application authorization.

Broadcast return counts mean queued/buffered sends, not client receipt.

## Recovery distinction

With Rust recovery enabled, offline connections retain room membership so room
broadcasts can enter their buffers. Without recovery, disconnect purges those
memberships. The supplied Perl server has different offline membership behavior;
see [Delivery and recovery](delivery-and-recovery.md).
