# Authentication and authorization

[Home](README.md)

## Three separate responsibilities

1. Application access: the connection possesses TOKEN_APP.
2. User authentication: the application identifies a user from valid credentials.
3. Authorization: that user may perform this operation or receive this data.

The generated starter implements the first check and marks where to implement
the second. It cannot supply your application's permission policy.

## Application credential

The client sends X-Rennari-App-Token as a handshake header. The server accesses
the lower-case header key in AuthInfo.headers and compares it using subtle.
The header is a generated application convention, not part of Frame.

A shared token proves possession, not program origin. Anyone who obtains it can
write another client. Do not put it in public browser JavaScript or distribute
it to untrusted users and expect it to remain private.

## User authentication

In auth.rs, replace authenticate_user. The demonstration currently returns:

```rust
Some(serde_json::json!({
    "id": "demo-user",
    "user_id": 1,
    "name": "demo"
}))
```

Use your own session or bearer-token validation. Return None to reject the
connection. Do not trust an incoming payload user_id to identify the sender.
The supplied callback is synchronous; integrate any asynchronous identity
lookup deliberately rather than blocking a runtime worker with slow work.

## AuthInfo

Fields are path, query and headers. Query parsing decodes percent escapes and
plus signs. Avoid query-string credentials even though the information is
available: URLs are often captured by operational tooling.

No auth callback or a callback returning None results in HTTP 401. The supplied
core accepts any Some(Value); it does not enforce a user-object schema or a
stable identity id. Enforce your identity contract yourself.

## Room and namespace access

Registering a namespace does not automatically restrict which authenticated
users can join it. Room joins and direct sends also require application checks.
Validate access before joining, sending private data or mutating domain state.

## Mock mode

Options.mock bypasses real authentication. Unlike the supplied Perl server,
this Rust version has no production-mode refusal guard. Leave mock disabled
for any exposed application.
