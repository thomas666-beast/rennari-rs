//! Rust client and server for the Rennari WebSocket protocol.

pub mod client;
pub mod generator;
pub mod protocol;
pub mod server;

pub use client::{
    Client,
    ClientHandler,
    ClientOptions,
};

pub use protocol::{
    DEFAULT_MAX_BYTES,
    Frame,
    ProtocolError,
    Serializer,
    decode,
    encode,
    valid_event_name,
    valid_id,
    valid_namespace_name,
    valid_offset,
};

pub use server::{
    AuthInfo,
    Context,
    Handler,
    Options,
    Server,
};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
