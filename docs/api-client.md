# Client API reference

[Home](README.md)

## ClientOptions

| Field | Default |
| --- | --- |
| serializer | Serializer::Msgpack |
| max_bytes | 65536 |
| ack_timeout | 5 seconds |
| retries | 3 retries after the initial attempt |
| extra_headers | Empty Vec<(String, String)> |

Client::new(url, options) constructs a disconnected client.

## Registration

- on(event, ClientHandler).await: register Arc<dyn Fn(Value) + Send + Sync>.
- on_fn(event, closure).await: convenient synchronous closure registration.
- on_namespace(namespace, event, ClientHandler).await: namespace-specific handler.

Handlers replace existing registrations. Register named namespaces before
connecting. There is no on_namespace_fn helper or off method in the supplied API.
Client callback panics are caught around the callback; invalid received binary
frames are silently ignored by the supplied decode path.

## Connection

connect(&mut self).await returns Result<(), Box<dyn Error + Send + Sync>>.
It builds the handshake request, applies extra_headers, opens the socket, starts
reader/writer tasks and queues predeclared namespace joins.

The method does not wait for namespace join confirmation. There is no public
connect/disconnect/error event system equivalent to the Perl client's local
lifecycle events. A wire handler registered under "connect" is not a local
connection callback; the generated starter explicitly calls events::connected.

disconnect(&mut self).await drops the sender, waits briefly on the reader and
clears pending acknowledgements. The supplied code does not implement a complete
public task-lifecycle monitor or automatic reconnection controller.

## Sending

- emit(event, Value).await -> Result<(), ProtocolError>
- emit_namespace(namespace, event, Value).await -> Result<(), ProtocolError>
- emit_with_ack(event, Value).await -> Result<Value, boxed error>
- emit_with_ack_namespace(namespace, event, Value).await -> same acknowledgement result

The payload is owned Value. Context send methods use &Value instead.
A successful emit means queued bytes, not confirmed receipt.

## Recovery state

session_id().await returns Option<String>. last_offset().await returns i64.
The supplied client recognizes recovery controls but does not automatically
reconnect/resume. Do not assume these values alone form a complete safe resume
controller or are reset in the same way as in the Perl implementation.
