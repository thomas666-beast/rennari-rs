# Changelog

## 0.3.0

### Breaking

- The server now requires an app token. `Options::app_token` must be set, or `Options.mock` enabled for development. `Server::router`, `Server::clone_router` and `Server::serve` fail without one.
- `AuthInfo` has two new fields, `token` and `auth`.
- A rejected login now closes the socket with code 4001 after the handshake. It no longer answers HTTP 401.

### Added

- First-message `auth` frame for browsers, with `auth_timeout` (5 seconds by default).
- `Options::allowed_origins`, with HTTP 403 for a disallowed origin.
- `Options::app_token`, `Options::allowed_origins` and `Options::auth_timeout` builders.
- Constant-time `tokens_match` and `valid_token_format`.
- Minimum supported Rust version 1.88.

## 0.2.0

- Initial release.
