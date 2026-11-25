# Rennari Rust documentation

Rennari is a Rust client and server for named events over WebSockets. This guide
covers the supplied 0.2.0 source and the revised YAML-based project generator.
It is not Socket.IO or Engine.IO compatible.

## Learning path

1. [Installation](installation.md)
2. [Quick start](quickstart.md)
3. [Generated project structure](project-structure.md)
4. [Configuration](configuration.md)
5. [Authentication and authorization](authentication.md)
6. [Events](events.md)
7. [Rooms and namespaces](rooms-and-namespaces.md)

## Reference and operations

- [Server API](api-server.md)
- [Client API](api-client.md)
- [Wire protocol and Perl interoperability](protocol.md)
- [Acknowledgements and recovery](delivery-and-recovery.md)
- [Testing](testing.md)
- [Deployment](deployment.md)
- [Troubleshooting](troubleshooting.md)

## Status

Documentation describes source behavior, not a claim of executed tests. The
previous Rust update supplied replacement generator/CLI/protocol files and
all generator templates. This documentation package supplies the root manifest
and docs; it is not a replacement for your existing src/ tree.

Snippets are partial unless described as complete. Add event snippets to your
existing registration code, and send client events only after connecting.
