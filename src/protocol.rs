use serde_json::{Map, Value};

pub const DEFAULT_MAX_BYTES: usize = 64 * 1024;

pub fn valid_event_name(name: &str) -> bool {
    (1..=64).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.:-".contains(&b))
}

pub fn valid_namespace_name(name: &str) -> bool {
    name.starts_with('/')
        && name.len() <= 64
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.:/-".contains(&b))
}

pub fn valid_id(id: i64) -> bool {
    id >= 0
}
pub fn valid_offset(offset: i64) -> bool {
    offset >= 0
}

#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    pub event: String,
    pub data: Value,
    pub id: Option<i64>,
    pub offset: Option<i64>,
    pub namespace: String,
}

impl Frame {
    pub fn new(event: impl Into<String>, data: Value) -> Self {
        Self {
            event: event.into(),
            data,
            id: None,
            offset: None,
            namespace: String::new(),
        }
    }
    pub fn with_id(mut self, id: i64) -> Self {
        self.id = Some(id);
        self
    }
    pub fn with_offset(mut self, offset: i64) -> Self {
        self.offset = Some(offset);
        self
    }
    pub fn with_namespace(mut self, nsp: impl Into<String>) -> Self {
        self.namespace = nsp.into();
        self
    }
}

#[derive(Debug)]
pub enum ProtocolError {
    InvalidEventName,
    InvalidNamespace,
    InvalidId,
    InvalidOffset,
    UnsupportedSerializer(String),
    EmptyInput,
    TooLarge,
    NotAMap,
    Malformed(String),
    Serialize(String),
    NotConnected,
}

impl std::fmt::Display for ProtocolError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidEventName => write!(f, "invalid event name"),
            Self::InvalidNamespace => write!(f, "invalid namespace"),
            Self::InvalidId => write!(f, "invalid id"),
            Self::InvalidOffset => write!(f, "invalid offset"),
            Self::UnsupportedSerializer(s) => write!(f, "unsupported serializer {s:?}"),
            Self::EmptyInput => write!(f, "empty input"),
            Self::TooLarge => write!(f, "frame exceeds max_bytes"),
            Self::NotAMap => write!(f, "not a map"),
            Self::Malformed(s) => write!(f, "malformed: {s}"),
            Self::Serialize(s) => write!(f, "serialize: {s}"),
            Self::NotConnected => write!(f, "not connected"),
        }
    }
}
impl std::error::Error for ProtocolError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Serializer {
    Msgpack,
    Json,
}
impl Serializer {
    pub fn from_name(name: Option<&str>) -> Result<Self, ProtocolError> {
        match name {
            None | Some("msgpack") => Ok(Self::Msgpack),
            Some("json") => Ok(Self::Json),
            Some(other) => Err(ProtocolError::UnsupportedSerializer(other.to_owned())),
        }
    }
}

pub fn encode(frame: &Frame, serializer: Serializer) -> Result<Vec<u8>, ProtocolError> {
    if !valid_event_name(&frame.event) {
        return Err(ProtocolError::InvalidEventName);
    }
    let mut raw = Map::new();
    raw.insert("e".into(), Value::String(frame.event.clone()));
    raw.insert("d".into(), frame.data.clone());
    if let Some(id) = frame.id {
        if !valid_id(id) {
            return Err(ProtocolError::InvalidId);
        }
        raw.insert("id".into(), Value::from(id));
    }
    if let Some(offset) = frame.offset {
        if !valid_offset(offset) {
            return Err(ProtocolError::InvalidOffset);
        }
        raw.insert("o".into(), Value::from(offset));
    }
    if !frame.namespace.is_empty() && frame.namespace != "/" {
        if !valid_namespace_name(&frame.namespace) {
            return Err(ProtocolError::InvalidNamespace);
        }
        raw.insert("n".into(), Value::String(frame.namespace.clone()));
    }
    match serializer {
        Serializer::Json => {
            serde_json::to_vec(&raw).map_err(|e| ProtocolError::Serialize(e.to_string()))
        }
        Serializer::Msgpack => {
            rmp_serde::to_vec_named(&raw).map_err(|e| ProtocolError::Serialize(e.to_string()))
        }
    }
}

fn decimal(value: &Value, max_digits: Option<usize>) -> Option<i64> {
    match value {
        Value::Number(number) => number.as_i64().filter(|v| *v >= 0),
        Value::String(text)
            if !text.is_empty()
                && text.bytes().all(|b| b.is_ascii_digit())
                && max_digits.is_none_or(|max| text.len() <= max) =>
        {
            text.parse::<i64>().ok()
        }
        _ => None,
    }
}

pub fn decode(
    bytes: &[u8],
    serializer: Serializer,
    max_bytes: usize,
) -> Result<Frame, ProtocolError> {
    if bytes.is_empty() {
        return Err(ProtocolError::EmptyInput);
    }
    if bytes.len() > max_bytes {
        return Err(ProtocolError::TooLarge);
    }
    // Decode a map explicitly. A derived struct may also accept a MessagePack
    // sequence, which is not a Rennari envelope. Presence of d is mandatory.
    let value: Value = match serializer {
        Serializer::Json => {
            serde_json::from_slice(bytes).map_err(|e| ProtocolError::Malformed(e.to_string()))?
        }
        Serializer::Msgpack => {
            rmp_serde::from_slice(bytes).map_err(|e| ProtocolError::Malformed(e.to_string()))?
        }
    };
    let map = value.as_object().ok_or(ProtocolError::NotAMap)?;
    let event = map
        .get("e")
        .and_then(Value::as_str)
        .filter(|name| valid_event_name(name))
        .ok_or(ProtocolError::InvalidEventName)?;
    let data = map
        .get("d")
        .ok_or_else(|| ProtocolError::Malformed("missing d".into()))?;
    let id = match map.get("id") {
        None => None,
        Some(value) => Some(decimal(value, Some(20)).ok_or(ProtocolError::InvalidId)?),
    };
    let offset = match map.get("o") {
        None => None,
        Some(value) => Some(decimal(value, None).ok_or(ProtocolError::InvalidOffset)?),
    };
    let namespace = match map.get("n") {
        None => String::new(),
        Some(Value::String(name)) if valid_namespace_name(name) => name.clone(),
        Some(_) => return Err(ProtocolError::InvalidNamespace),
    };
    Ok(Frame {
        event: event.into(),
        data: data.clone(),
        id,
        offset,
        namespace,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn round_trip() {
        for serializer in [Serializer::Json, Serializer::Msgpack] {
            let frame = Frame::new("chat", json!({"text":"hello"}))
                .with_id(7)
                .with_offset(3)
                .with_namespace("/chat");
            assert_eq!(
                decode(
                    &encode(&frame, serializer).unwrap(),
                    serializer,
                    DEFAULT_MAX_BYTES
                )
                .unwrap(),
                frame
            );
        }
    }
    #[test]
    fn rejects_missing_data_and_non_maps() {
        assert!(decode(br#"{"e":"ping"}"#, Serializer::Json, DEFAULT_MAX_BYTES).is_err());
        assert!(
            decode(
                br#"{"e":"ping","d":null}"#,
                Serializer::Json,
                DEFAULT_MAX_BYTES
            )
            .is_ok()
        );
        let array = rmp_serde::to_vec(&json!(["ping", {}])).unwrap();
        assert!(matches!(
            decode(&array, Serializer::Msgpack, DEFAULT_MAX_BYTES),
            Err(ProtocolError::NotAMap)
        ));
    }
    #[test]
    fn perl_decimal_strings() {
        let frame = decode(
            br#"{"e":"ping","d":{},"id":"0007","o":"3"}"#,
            Serializer::Json,
            DEFAULT_MAX_BYTES,
        )
        .unwrap();
        assert_eq!(frame.id, Some(7));
        assert_eq!(frame.offset, Some(3));
    }
    #[test]
    fn default_namespace_omitted() {
        let data = encode(
            &Frame::new("ping", Value::Null).with_namespace("/"),
            Serializer::Json,
        )
        .unwrap();
        assert!(
            !serde_json::from_slice::<Value>(&data)
                .unwrap()
                .as_object()
                .unwrap()
                .contains_key("n")
        );
    }
}
