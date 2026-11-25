# Compatibility boundaries

## Shared protocol target

Rust and Perl use the e/d/id/o/n map envelope, matching event/namespace character
rules, optional default namespace, MessagePack map encoding or JSON, binary
WebSocket messages, and the same basic control-event names and close codes.
The revised starters on both sides use X-Rennari-App-Token and matching YAML
TOKEN_APP values. This header is starter policy, not a mandatory wire field.

Use a Rust client with the revised Perl server or a Perl client with the revised
Rust server only after registering matching application events and testing the
actual deployment. Earlier Perl starters used different authentication policy.

## Decoder changes

The replacement protocol.rs requires a map, checks presence of d even when its
value is null, and rejects invalid optional fields rather than silently treating
null id/o/n as missing. It accepts decimal strings for id and o, as the Perl
validators do, when they fit non-negative i64. Namespace omission remains an
empty internal string; explicit / remains valid. Unknown keys remain accepted.

The Rust public Frame API keeps i64. Perl's id validator permits up to 20 decimal
digits, a larger input domain than non-negative i64. Full numeric-domain parity
is not implemented. Use small non-negative integer ids/offsets, and keep them
within JavaScript's exact integer range if JavaScript is introduced.

Payloads use serde_json::Value in Rust. Treat the shared payload domain as JSON
compatible data; arbitrary MessagePack binary/extension values are not supported.
This is not a byte-for-byte canonical serialization promise or a serializer
negotiation system. Both peers must agree on serialization before connecting.

## Cross-language test

Hand-authored fixtures in tests/perl_wire.rs test the target envelope; they are
not captured Perl executions. For an actual encode/decode exchange with your
installed Perl implementation:

```sh
RENNARI_PERL_LIB=/absolute/path/to/perl-project/lib cargo test --test perl_live -- --ignored
```

This test-only variable locates Perl modules; it is not an exported auth token.
The test sends a Rust frame to the Perl decoder/encoder and decodes its output
in Rust for both serializers. It does not exercise a WebSocket handshake,
server event routing, namespace join ordering or recovery.

## Runtime differences intentionally not hidden

This overlay does not replace client.rs or server.rs. Their supplied behavior
is NOT identical to the Perl runtime:

- Rust awaits asynchronous handlers; the Perl server uses the immediate return.
- Rust recovery retains offline room membership and can buffer room broadcasts;
  the supplied Perl server detaches it and does not buffer those broadcasts.
- Rust resume compares the entire identity value; Perl checks the stable id.
- Rust has a recovery frame-count cap but no recovery byte cap in the supplied
  Options; Perl has both.
- Rust has no production mock guard matching Perl's protection. Do not enable
  mock in exposed deployments.
- Rust auth accepts any Some(Value), rather than enforcing Perl's identity hash
  and stable-id rules. The starter supplies an object, but custom auth must be
  designed carefully.
- The supplied Rust client has no public disconnect/error event notification,
  automatic reconnect or complete resume orchestration. After remote closure
  the generated client may continue waiting for Ctrl+C.
- Supplied Rust client task lifecycle and remote-close handling need dedicated
  tests; this overlay does not claim to repair writer/reader shutdown issues.
- Rust server send failures and callback panic handling are not identical to
  Perl's reply/error behavior.
- The existing dependency configuration does not select a client TLS backend;
  configure and test one before expecting secure wss:// connections to work.

Neither implementation provides exactly-once delivery or durable replay of all
online-but-lost frames. Retries can duplicate side effects. Use application
idempotency and persistence for important operations.

## Deployment details

Configuration paths use compile-time CARGO_MANIFEST_DIR, not a relocatable
installation search. Moving a compiled binary alone does not move its expected
configuration path. Add an explicit runtime path option before packaging a
relocatable application.

A shared application token is not proof of client origin and must not be shipped
to untrusted clients. Replace demo user authentication, authorize rooms/events,
use TLS outside loopback, and apply resource/rate limits. These templates are a
starting point, not a complete production security boundary.
