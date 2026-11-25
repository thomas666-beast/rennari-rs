# Deployment

[Home](README.md)

## Security checklist

- Replace the demo identity with real user authentication.
- Keep TOKEN_APP private and separate from per-user credentials.
- Authorize sensitive events, room joins, broadcasts and direct recipients.
- Validate payload types, names, lengths and permitted operations.
- Configure and test a TLS backend and wss:// before non-local use.
- Review browser Origin/authentication policy if a browser transport is added.
- Keep mock disabled: this Rust source has no production refusal guard.
- Do not log secrets, recovery session ids or sensitive raw payloads.

## Resources

The supplied implementation uses unbounded outbound channels. Recovery has a
per-session frame limit, not a byte limit or global memory limit. Review queue
backpressure, payload sizing, event rates, connection counts and slow readers
before exposing the service.

The server applies WebSocket message/frame limits and protocol max_bytes.
The client protocol limit is checked after receiving a message; assess transport
limits separately for your client deployment.

## Processes and state

Connections, rooms and recovery state are in-process. A broadcast does not span
workers automatically. Process restart loses recovery state. Routing affinity
does not provide durable messaging or shared membership.

Persist important state and add an application-level resynchronization path.
Retries require duplicate-safe business operations.

## Binary packaging

Starter configuration paths embed CARGO_MANIFEST_DIR at compile time. Add a
runtime --config option or a deployment-specific configuration path before moving
only binaries to other systems. The starter does not implement hot reload.

## Shutdown

The generated client handles Ctrl+C by disconnecting. The convenience server
serve method does not supply a complete graceful-shutdown orchestration API.
Use explicit listener/router lifecycle control when your deployment requires it;
review server.shutdown state cleanup rather than treating it as listener shutdown.
