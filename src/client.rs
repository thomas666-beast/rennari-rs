use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::Value;
use tokio::sync::{mpsc, oneshot, Mutex};
use tokio::task::JoinHandle;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::{connect_async, tungstenite::Message};

use crate::protocol::{
    decode, encode, Frame, ProtocolError, Serializer, DEFAULT_MAX_BYTES,
};

pub type ClientHandler = Arc<dyn Fn(Value) + Send + Sync>;

pub struct ClientOptions {
    pub serializer: Serializer,
    pub max_bytes: usize,
    pub ack_timeout: Duration,
    pub retries: u32,
    pub extra_headers: Vec<(String, String)>,
}

impl Default for ClientOptions {
    fn default() -> Self {
        Self {
            serializer: Serializer::Msgpack,
            max_bytes: DEFAULT_MAX_BYTES,
            ack_timeout: Duration::from_secs(5),
            retries: 3,
            extra_headers: Vec::new(),
        }
    }
}

struct State {
    handlers: HashMap<String, HashMap<String, ClientHandler>>,
    pending: HashMap<i64, oneshot::Sender<Value>>,
    next_id: i64,
    session_id: Option<String>,
    last_offset: i64,
}

pub struct Client {
    url: String,
    options: ClientOptions,
    state: Arc<Mutex<State>>,
    tx: Option<mpsc::UnboundedSender<Vec<u8>>>,
    reader: Option<JoinHandle<()>>,
}

impl Client {
    pub fn new(url: impl Into<String>, options: ClientOptions) -> Self {
        Self {
            url: url.into(),
            options,
            state: Arc::new(Mutex::new(State {
                handlers: HashMap::new(),
                pending: HashMap::new(),
                next_id: 0,
                session_id: None,
                last_offset: -1,
            })),
            tx: None,
            reader: None,
        }
    }

    pub async fn on(&self, event: &str, handler: ClientHandler) {
        let mut state = self.state.lock().await;

        state
            .handlers
            .entry("/".to_string())
            .or_default()
            .insert(event.to_string(), handler);
    }

    /// Register a closure:
    ///
    /// client.on_fn("chat", |payload| println!("{payload}")).await;
    pub async fn on_fn<F>(&self, event: &str, handler: F)
    where
        F: Fn(Value) + Send + Sync + 'static,
    {
        self.on(event, Arc::new(handler)).await;
    }

    pub async fn on_namespace(
        &self,
        namespace: &str,
        event: &str,
        handler: ClientHandler,
    ) {
        let mut state = self.state.lock().await;

        state
            .handlers
            .entry(namespace.to_string())
            .or_default()
            .insert(event.to_string(), handler);
    }

    pub async fn connect(
        &mut self,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        if self.tx.is_some()
            && self
                .reader
                .as_ref()
                .is_some_and(|reader| !reader.is_finished())
        {
            return Err("already connected".into());
        }

        let mut request = self.url.as_str().into_client_request()?;

        for (key, value) in &self.options.extra_headers {
            request.headers_mut().insert(
                key.parse::<http::header::HeaderName>()?,
                value.parse::<http::header::HeaderValue>()?,
            );
        }

        let (websocket, _) =
            connect_async(request).await.map_err(|error| match error {
                tokio_tungstenite::tungstenite::Error::Http(response) => {
                    format!(
                        "server refused the connection (HTTP {}); \
                         check the URL and token",
                        response.status().as_u16()
                    )
                }
                other => other.to_string(),
            })?;

        let (mut sink, mut stream) = websocket.split();

        let (tx, mut rx) = mpsc::unbounded_channel::<Vec<u8>>();

        let writer = tokio::spawn(async move {
            while let Some(bytes) = rx.recv().await {
                if sink.send(Message::Binary(bytes)).await.is_err() {
                    break;
                }
            }

            let _ = sink.close().await;
        });

        let state = self.state.clone();
        let serializer = self.options.serializer;
        let max_bytes = self.options.max_bytes;

        let reader = tokio::spawn(async move {
            while let Some(message) = stream.next().await {
                let Ok(message) = message else {
                    break;
                };

                if matches!(message, Message::Close(_)) {
                    break;
                }

                if let Message::Binary(bytes) = message
                    && let Ok(frame) = decode(&bytes, serializer, max_bytes)
                {
                    dispatch_frame(state.clone(), frame).await;
                }
            }

            // Fail waiting acknowledgements when the connection disappears.
            state.lock().await.pending.clear();

            let _ = writer.await;
        });

        self.tx = Some(tx.clone());
        self.reader = Some(reader);

        let namespaces: Vec<String> = {
            let state = self.state.lock().await;

            state
                .handlers
                .keys()
                .filter(|name| name.as_str() != "/")
                .cloned()
                .collect()
        };

        for namespace in namespaces {
            let frame = Frame::new(
                "rennari_nsp",
                serde_json::json!({ "name": namespace }),
            );

            let bytes = encode(&frame, self.options.serializer)?;

            let _ = tx.send(bytes);
        }

        Ok(())
    }

    pub async fn disconnect(&mut self) {
        if let Some(tx) = self.tx.take() {
            drop(tx);
        }

        if let Some(reader) = self.reader.take() {
            let _ =
                tokio::time::timeout(Duration::from_millis(500), reader).await;
        }

        self.state.lock().await.pending.clear();
    }

    pub async fn emit(
        &self,
        event: &str,
        payload: Value,
    ) -> Result<(), ProtocolError> {
        self.emit_namespace("/", event, payload).await
    }

    pub async fn emit_namespace(
        &self,
        namespace: &str,
        event: &str,
        payload: Value,
    ) -> Result<(), ProtocolError> {
        let tx = self
            .tx
            .as_ref()
            .ok_or(ProtocolError::NotConnected)?;

        let frame = Frame::new(event, payload).with_namespace(namespace);
        let bytes = encode(&frame, self.options.serializer)?;

        tx.send(bytes)
            .map_err(|_| ProtocolError::NotConnected)
    }

    pub async fn emit_with_ack(
        &self,
        event: &str,
        payload: Value,
    ) -> Result<Value, Box<dyn std::error::Error + Send + Sync>> {
        self.emit_with_ack_namespace("/", event, payload).await
    }

    pub async fn emit_with_ack_namespace(
        &self,
        namespace: &str,
        event: &str,
        payload: Value,
    ) -> Result<Value, Box<dyn std::error::Error + Send + Sync>> {
        let tx = self
            .tx
            .as_ref()
            .ok_or_else(|| {
                Box::<dyn std::error::Error + Send + Sync>::from(
                    "not connected",
                )
            })?
            .clone();

        // Reuse the same protocol id for every retry.
        let id = {
            let mut state = self.state.lock().await;

            state.next_id += 1;
            state.next_id
        };

        let frame = Frame::new(event, payload)
            .with_id(id)
            .with_namespace(namespace);

        let bytes = encode(&frame, self.options.serializer)?;

        let mut attempts = 0;

        loop {
            attempts += 1;

            let (ack_tx, ack_rx) = oneshot::channel();

            self.state.lock().await.pending.insert(id, ack_tx);

            if tx.send(bytes.clone()).is_err() {
                self.state.lock().await.pending.remove(&id);

                return Err("not connected".into());
            }

            match tokio::time::timeout(
                self.options.ack_timeout,
                ack_rx,
            )
            .await
            {
                Ok(Ok(value)) => return Ok(value),

                Ok(Err(_)) => {
                    return Err("connection closed before ack".into());
                }

                Err(_) => {
                    self.state.lock().await.pending.remove(&id);

                    if attempts > self.options.retries {
                        return Err(
                            format!("ack timeout for '{event}'").into()
                        );
                    }
                }
            }
        }
    }

    pub async fn session_id(&self) -> Option<String> {
        self.state.lock().await.session_id.clone()
    }

    pub async fn last_offset(&self) -> i64 {
        self.state.lock().await.last_offset
    }
}

async fn dispatch_frame(state: Arc<Mutex<State>>, frame: Frame) {
    if let Some(offset) = frame.offset {
        let mut state = state.lock().await;

        if offset > state.last_offset {
            state.last_offset = offset;
        }
    }

    if frame.event == "rennari_session" {
        if let Some(session_id) =
            frame.data.get("id").and_then(|value| value.as_str())
        {
            state.lock().await.session_id = Some(session_id.to_string());
        }

        return;
    }

    if frame.event == "rennari_nsp_ok" {
        return;
    }

    if frame.event == "rennari_resumed" {
        if let Some(session_id) = frame
            .data
            .get("session_id")
            .and_then(|value| value.as_str())
        {
            state.lock().await.session_id = Some(session_id.to_string());
        }

        return;
    }

    if frame.event == "rennari_resume_failed" {
        let mut state = state.lock().await;

        state.session_id = None;
        state.last_offset = -1;

        return;
    }

    if frame.event == "rennari_ack" {
        if let Some(id) =
            frame.data.get("id").and_then(|value| value.as_i64())
        {
            let mut state = state.lock().await;

            if let Some(sender) = state.pending.remove(&id) {
                let _ = sender.send(frame.data.clone());
            }
        }

        return;
    }

    let namespace = if frame.namespace.is_empty() {
        "/".to_string()
    } else {
        frame.namespace.clone()
    };

    let handler = {
        let state = state.lock().await;

        state
            .handlers
            .get(&namespace)
            .and_then(|handlers| handlers.get(&frame.event))
            .cloned()
    };

    if let Some(handler) = handler {
        let data = frame.data;

        // A panicking application callback must not stop the reader.
        let _ = std::panic::catch_unwind(
            std::panic::AssertUnwindSafe(|| handler(data)),
        );
    }
}
