# Troubleshooting

[Home](README.md)

| Symptom | Check |
| --- | --- |
| Missing include_str template | Copy all templates from the code update, not just generator.rs |
| Cargo example path missing | Preserve your existing examples/app.rs and examples/client.rs |
| TOKEN_APP validation error | Match private values, 32–256 allowed ASCII characters |
| Unknown YAML field | Remove demo settings or explicitly extend the typed loader |
| HTTP 401 | App-token header, user authentication, proxy header forwarding |
| Bad frame | Match serializers and inspect envelope and receiver size limit |
| 4003 | Register the exact event name in the correct namespace |
| 4005 | Register the namespace and its client handler before connecting |
| Extra/missing reply | Some(value) sends reply; None suppresses it |
| Client waits after server closes | Starter has no public remote-disconnect notification; Ctrl+C exits |
| wss:// fails | Configure and test a compatible TLS backend and trust settings |
| Moving binary breaks YAML lookup | Replace compile-time manifest paths with runtime deployment paths |
| Room messages differ from Perl recovery | Rust retains offline memberships; supplied Perl server does not |
| Resume fails for same user | Rust compares the entire identity Value, not only id |
| Another worker cannot resume | Recovery is process-local and in-memory |

For bug reports include crate/compiler versions, serializer, sanitized HTTP or
close status, a minimal reproduction and the exact generated project style.
Never publish live app tokens, user credentials or recovery session ids.
