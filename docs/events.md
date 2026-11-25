# Events

[Home](README.md)

## Server handlers

Add handlers to the Server builder before serving:

```rust
let server = server.on_async("greet", |_ctx, payload| async move {
    let Some(name) = payload.get("name").and_then(|v| v.as_str()) else {
        return Some(serde_json::json!({"error": "name required"}));
    };
    if name.is_empty() || name.chars().count() > 80 {
        return Some(serde_json::json!({"error": "invalid name"}));
    }
    Some(serde_json::json!({"message": format!("Hello, {name}")}))
});
```

Some(value) sends an automatic reply event. None sends no automatic reply.
Rust awaits on_async handler futures; do not copy Perl's immediate-return
limitations onto this implementation.

## Named response

```rust
let server = server.on_async("ping", |ctx, payload| async move {
    ctx.send_to_self("pong", &serde_json::json!({"got": payload})).await;
    None
});
```

## Client receive and send

Register before connecting:

```rust
client.on_fn("reply", |payload| {
    println!("reply: {payload}");
}).await;
```

After connect().await succeeds:

```rust
client.emit("greet", serde_json::json!({"name": "Alice"})).await?;
```

on_fn callbacks receive the payload, not a client reference. They are synchronous
Fn(Value) closures. Use your own channels/tasks to trigger asynchronous work.
Do not block the reader task with expensive processing.

## Correlation

The protocol id requests an acknowledgement; it is not automatically copied
into application replies. Concurrent request/result workflows should include
an application request key in the payload and copy it into the result.

## Errors and registration

Registration replaces the existing callback for the same namespace/event.
Reserve rennari_ names for controls. The Rust registration APIs do not validate
all names at registration; the protocol encoder/decoder validates wire names.

An unknown regular event closes with 4003 outside mock mode. A handler future
panic reported through its spawned task closes with 4004. The supplied server
does not wrap all lifecycle callback invocations in panic isolation. Returning
an error object is normal application data and can still be acknowledged.
