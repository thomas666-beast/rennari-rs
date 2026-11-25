# Wire protocol and Perl interoperability

[Home](README.md)

## Envelope

```text
{ e: event_name, d: payload, id: optional_ack_id,
  o: optional_recovery_offset, n: optional_namespace }
```

Maps are encoded as MessagePack or JSON inside binary WebSocket messages.
Selecting JSON does not switch to WebSocket text frames. The default namespace
is / and is omitted when encoded. No serializer negotiation is performed.

## Validation in the replacement protocol.rs

- Event: 1–64 ASCII letters, digits, underscores, periods, colons or hyphens.
- Namespace: / followed by up to 63 allowed ASCII characters from letters,
  digits, underscores, periods, colons, slashes or hyphens.
- id and o: non-negative i64; decimal strings are also accepted when representable.
- d must exist; null is a valid value.
- id/o/n present as null are invalid rather than treated as absent.
- Input must be a map and no more than max_bytes; default 65536 bytes.
- Unknown extra keys are accepted.

This replacement deliberately tightens envelope validation relative to a derived
RawFrame deserializer. Review older tests expecting different error variants.

## Core helpers

Frame::new(event, Value), with_id, with_offset and with_namespace build frames.
encode(&frame, serializer) returns Vec<u8>. decode(bytes, serializer, max_bytes)
returns Frame. encode does not enforce a receiver size limit.

## Controls

| Event | Direction | Data |
| --- | --- | --- |
| rennari_nsp | Client to server | name |
| rennari_nsp_ok | Server to client | name |
| rennari_ack | Server to client | id |
| rennari_session | Server to client | id |
| rennari_resume | Client to server | session_id, offset |
| rennari_resumed | Server to client | session_id, offset |
| rennari_resume_failed | Server to client | reason |

These event names are reserved by convention. Do not use them for business events.

## Close codes

4002: bad frame. 4003: unknown event outside mock mode. 4004: handler-task error.
4005: unknown/unjoined namespace. 4006: recovery disabled for a resume request.
Transport-level size errors may close through WebSocket transport behavior
instead of reaching the application decoder's 4002 path.

## Perl compatibility boundary

Both updated starters check the same X-Rennari-App-Token header. Original
starters with different authentication policy need updating separately.

Use JSON-compatible payloads. Rust's serde_json::Value does not represent all
possible MessagePack extension/binary types. Rust i64 ids cover a smaller domain
than Perl's 20-digit validator. For JavaScript interoperability, also stay within
its exact integer range.

Shared framing does not mean identical runtime behavior: Rust awaits async
handlers, retains offline room membership for recovery, compares whole identities
on resume, and lacks Perl's production mock guard and byte-buffer cap.

The update includes opt-in Perl framing exchange tests. Neither those unexecuted
tests nor hand-authored fixtures establish tested end-to-end WebSocket parity.
