# Acknowledgements, retries and recovery

[Home](README.md)

## Acknowledgements

From a connected client:

```rust
let ack = client.emit_with_ack("save", serde_json::json!({
    "operation_id": "your-unique-operation-key",
    "text": "draft"
})).await?;
println!("ack: {ack}");
```

Register a save handler on the server first. One protocol id is reused for all
retries. Defaults allow an initial attempt plus three retries, each with a
five-second acknowledgement timeout. Pending acknowledgements are cleared when
the reader observes closure; callers can receive a connection-closed error.

The server awaits its async handler before replying/acknowledging. A returned
application error object can still be acknowledged. Acknowledgement does not
mean exactly-once processing or business success.

The supplied Rust server does not condition acknowledgement on checking the
boolean result of its automatic-reply send. Do not treat an ack as proof that
the application reply was delivered.

## Duplicate operations

The server does not deduplicate protocol ids. A missing ack leaves the outcome
uncertain. Important operations need an application operation_id and a durable,
authorized duplicate check coordinated with the side effect in your storage.

## Recovery options

Enable in the server Options constructor, not by adding unused YAML fields:

```rust
let options = rennari::Options {
    recovery: true,
    recovery_window_secs: 120,
    recovery_buffer_limit: 1000,
    ..rennari::Options::default()
};
```

Integrate these options with the starter's authentication builder deliberately;
do not replace its auth options with this unauthenticated illustrative value.

## What is retained

The server announces a private session id, tracks outbound offsets and keeps an
offline connection record when recovery is enabled. Offline namespace/room
memberships remain, so broadcasts can be buffered. Exceeding the frame-count
limit drops the session and removes memberships.

There is no byte cap in this Rust Options type. Per-session frame caps do not
bound aggregate memory or the size of every buffered payload.

## Resume

The wire request is rennari_resume with session_id and offset. The server requires
an offline session whose entire identity Value matches the new connection's
identity. Changes to non-id identity fields can therefore prevent resumption.
It transfers membership to the new connection and replays buffered offsets after
the supplied value. This differs from Perl's stable-id owner check.

The supplied client has no automatic reconnect/resume orchestration. Implement
and test the new-session/resumed-session transition explicitly before using it.

## Limits

Only offline sends are buffered; online-but-lost frames are not replay history.
Replay queueing is not client receipt confirmation. State is in memory in one
process, not shared across workers, durable across restarts or an audit log.

Perl's supplied server detaches offline room members, unlike Rust. Do not promise
identical missed-room-message recovery across the two implementations.
