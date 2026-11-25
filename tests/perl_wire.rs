use rennari::{DEFAULT_MAX_BYTES, Frame, Serializer, decode, encode};
use serde_json::{Value, json};

// Hand-authored protocol fixtures, not proof of executed Perl interoperability.
#[test]
fn known_messagepack_map() {
    // {"e":"ping", "d":{"n":1}}
    let bytes = [
        0x82, 0xa1, b'e', 0xa4, b'p', b'i', b'n', b'g', 0xa1, b'd', 0x81, 0xa1, b'n', 0x01,
    ];
    let frame = decode(&bytes, Serializer::Msgpack, DEFAULT_MAX_BYTES).unwrap();
    assert_eq!(frame.event, "ping");
    assert_eq!(frame.data, json!({"n":1}));
}
#[test]
fn json_envelope_and_control_payloads() {
    let frame = decode(
        br#"{"e":"chat","d":{"text":"hello"},"id":7,"o":3,"n":"/chat"}"#,
        Serializer::Json,
        DEFAULT_MAX_BYTES,
    )
    .unwrap();
    assert_eq!(frame.namespace, "/chat");
    assert_eq!(frame.id, Some(7));
    let ack = encode(
        &Frame::new("rennari_ack", json!({"id":7})),
        Serializer::Json,
    )
    .unwrap();
    let value: Value = serde_json::from_slice(&ack).unwrap();
    assert_eq!(value, json!({"e":"rennari_ack","d":{"id":7}}));
}
#[test]
fn malformed_optional_fields_rejected() {
    for input in [
        r#"{"e":"ping","d":{},"id":null}"#,
        r#"{"e":"ping","d":{},"o":-1}"#,
        r#"{"e":"ping","d":{},"n":null}"#,
        r#"{"e":"ping","d":{},"id":"99999999999999999999"}"#,
    ] {
        assert!(decode(input.as_bytes(), Serializer::Json, DEFAULT_MAX_BYTES).is_err());
    }
}
