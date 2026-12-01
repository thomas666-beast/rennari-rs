use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::extract::State;
use axum::extract::ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade};
use axum::response::IntoResponse;
use axum::routing::get;
use futures_util::stream::SplitStream;
use futures_util::{SinkExt, StreamExt};
use rand::RngCore;
use serde_json::Value;
use tokio::sync::{Mutex, mpsc};

use crate::protocol::{DEFAULT_MAX_BYTES, Frame, Serializer, decode, encode};

pub type Handler = Arc<dyn Fn(&Context, Value) -> Option<Value> + Send + Sync>;

pub type HandlerFuture = Pin<Box<dyn Future<Output = Option<Value>> + Send>>;

pub type AsyncHandler = Arc<dyn Fn(Context, Value) -> HandlerFuture + Send + Sync>;

pub type AuthCb = Arc<dyn Fn(&AuthInfo) -> Option<Value> + Send + Sync>;

pub type ConnectCb = Arc<dyn Fn(&Context, &Value) + Send + Sync>;

pub type DisconnectCb = Arc<dyn Fn(&Context, &Value) + Send + Sync>;

pub type ErrorCb = Arc<dyn Fn(&Context, &str, &str) + Send + Sync>;

pub enum Out {
    Frame(Vec<u8>),
    Close(u16),
}

fn wrap_sync(handler: Handler) -> AsyncHandler {
    Arc::new(move |context, payload| {
        let handler = handler.clone();

        Box::pin(async move { handler(&context, payload) })
    })
}

pub struct AuthInfo {
    pub path: String,
    pub query: HashMap<String, String>,
    /// Header names are lowercase.
    pub headers: HashMap<String, String>,
    /// The user's bearer token: `Authorization: Bearer <token>`, or the
    /// `token` field of the first `auth` frame.
    pub token: Option<String>,
    /// Other fields of the first `auth` frame (empty for header logins).
    /// `app_token` is removed before your callback sees them.
    pub auth: serde_json::Map<String, Value>,
}

pub struct Options {
    pub auth_cb: Option<AuthCb>,
    pub app_token: Option<String>,
    pub allowed_origins: Option<Vec<String>>,
    pub auth_timeout: Duration,
    pub serializer: Serializer,
    pub max_bytes: usize,
    pub recovery: bool,
    pub recovery_window_secs: u64,
    pub mock: bool,
    pub recovery_buffer_limit: usize,
}

impl Options {
    /// Layer 2 (optional): runs only after the app token was accepted.
    pub fn auth<F>(mut self, callback: F) -> Self
    where
        F: Fn(&AuthInfo) -> Option<Value> + Send + Sync + 'static,
    {
        self.auth_cb = Some(Arc::new(callback));
        self
    }

    /// Layer 1: the shared app token (32-256 characters from A-Za-z0-9._~-).
    pub fn app_token(mut self, token: impl Into<String>) -> Self {
        self.app_token = Some(token.into());
        self
    }

    /// Browser origins that may connect. An empty list means not checked.
    pub fn allowed_origins<I, S>(mut self, origins: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.allowed_origins = Some(origins.into_iter().map(Into::into).collect());
        self
    }

    pub fn auth_timeout(mut self, timeout: Duration) -> Self {
        self.auth_timeout = timeout;
        self
    }
}

impl Clone for Options {
    fn clone(&self) -> Self {
        Self {
            auth_cb: self.auth_cb.clone(),
            app_token: self.app_token.clone(),
            allowed_origins: self.allowed_origins.clone(),
            auth_timeout: self.auth_timeout,
            serializer: self.serializer,
            max_bytes: self.max_bytes,
            recovery: self.recovery,
            recovery_window_secs: self.recovery_window_secs,
            mock: self.mock,
            recovery_buffer_limit: self.recovery_buffer_limit,
        }
    }
}

impl Default for Options {
    fn default() -> Self {
        Self {
            auth_cb: None,
            app_token: None,
            allowed_origins: None,
            auth_timeout: Duration::from_secs(5),
            serializer: Serializer::Msgpack,
            max_bytes: DEFAULT_MAX_BYTES,
            recovery: false,
            recovery_window_secs: 120,
            mock: false,
            recovery_buffer_limit: 1000,
        }
    }
}

pub struct Server {
    pub state: Arc<Mutex<ServerState>>,
    on_connect: Option<ConnectCb>,
    on_disconnect: Option<DisconnectCb>,
    on_error: Option<ErrorCb>,
}

impl Clone for Server {
    fn clone(&self) -> Self {
        Self {
            state: self.state.clone(),
            on_connect: self.on_connect.clone(),
            on_disconnect: self.on_disconnect.clone(),
            on_error: self.on_error.clone(),
        }
    }
}

pub struct ServerState {
    pub options: Options,
    pub namespaces: HashMap<String, Namespace>,
    pub connections: HashMap<i64, Connection>,
    pub sessions: HashMap<String, Session>,
    pub next_id: i64,
}

pub struct Namespace {
    pub handlers: HashMap<String, AsyncHandler>,
    pub rooms: HashMap<String, HashSet<i64>>,
    pub members: HashSet<i64>,
}

pub struct Connection {
    pub identity: Value,
    pub session_id: String,
    pub namespaces: HashSet<String>,
    pub offset: i64,
    pub offline: bool,
    pub outbox: mpsc::UnboundedSender<Out>,
}

pub struct Session {
    pub identity: Value,
    pub namespaces: HashSet<String>,
    pub rooms: HashMap<String, Vec<String>>,
    pub offset: i64,
    pub buffered: Vec<(i64, Vec<u8>)>,
    pub conn_id: i64,
    pub offline: bool,
    pub generation: u64,
}

#[derive(Clone)]
pub struct Context {
    pub server: Arc<Mutex<ServerState>>,
    pub conn_id: i64,
    pub namespace: String,
}

impl Server {
    pub fn new(options: Options) -> Self {
        let mut state = ServerState {
            options,
            namespaces: HashMap::new(),
            connections: HashMap::new(),
            sessions: HashMap::new(),
            next_id: 0,
        };

        state.namespaces.insert(
            "/".to_string(),
            Namespace {
                handlers: HashMap::new(),
                rooms: HashMap::new(),
                members: HashSet::new(),
            },
        );

        Self {
            state: Arc::new(Mutex::new(state)),
            on_connect: None,
            on_disconnect: None,
            on_error: None,
        }
    }

    fn configure<R>(&self, callback: impl FnOnce(&mut ServerState) -> R) -> R {
        let mut state = self.state.try_lock().expect(
            "configure the Server (on, on_async, ...) \
             before it starts serving",
        );

        callback(&mut state)
    }

    pub fn on(self, event: &str, handler: Handler) -> Self {
        self.configure(|state| {
            if let Some(namespace) = state.namespaces.get_mut("/") {
                namespace
                    .handlers
                    .insert(event.to_string(), wrap_sync(handler));
            }
        });

        self
    }

    pub fn on_async<F, Fut>(self, event: &str, handler: F) -> Self
    where
        F: Fn(Context, Value) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Option<Value>> + Send + 'static,
    {
        let handler: AsyncHandler =
            Arc::new(move |context, payload| Box::pin(handler(context, payload)));

        self.configure(|state| {
            if let Some(namespace) = state.namespaces.get_mut("/") {
                namespace.handlers.insert(event.to_string(), handler);
            }
        });

        self
    }

    pub fn on_namespace_async<F, Fut>(self, namespace: &str, event: &str, handler: F) -> Self
    where
        F: Fn(Context, Value) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Option<Value>> + Send + 'static,
    {
        let handler: AsyncHandler =
            Arc::new(move |context, payload| Box::pin(handler(context, payload)));

        self.configure(|state| {
            new_namespace(state, namespace)
                .handlers
                .insert(event.to_string(), handler);
        });

        self
    }

    /// Fails closed: a server without a valid app token refuses to start
    /// unless mock mode is on.
    pub fn check_ready(&self) -> Result<(), String> {
        let state = self
            .state
            .try_lock()
            .map_err(|_| "server state is busy".to_string())?;

        if !state.options.mock
            && !state
                .options
                .app_token
                .as_deref()
                .is_some_and(valid_token_format)
        {
            return Err("app_token is required: 32-256 characters from \
                        A-Za-z0-9._~- (or enable mock mode for development)"
                .to_string());
        }

        Ok(())
    }

    pub async fn serve(self, address: impl tokio::net::ToSocketAddrs) -> std::io::Result<()> {
        self.check_ready()
            .map_err(|message| std::io::Error::new(std::io::ErrorKind::InvalidInput, message))?;

        if self
            .state
            .try_lock()
            .map(|state| state.options.allowed_origins.is_none())
            .unwrap_or(false)
        {
            eprintln!(
                "[rennari] warning: allowed_origins is not set: \
                 the browser Origin header is not checked"
            );
        }

        let listener = tokio::net::TcpListener::bind(address).await?;

        println!("[rennari] listening on ws://{}/ws", listener.local_addr()?);

        axum::serve(listener, self.router()).await
    }

    pub fn on_connect<F>(mut self, callback: F) -> Self
    where
        F: Fn(&Context, &Value) + Send + Sync + 'static,
    {
        self.on_connect = Some(Arc::new(callback));
        self
    }

    pub fn on_disconnect<F>(mut self, callback: F) -> Self
    where
        F: Fn(&Context, &Value) + Send + Sync + 'static,
    {
        self.on_disconnect = Some(Arc::new(callback));
        self
    }

    pub fn on_error<F>(mut self, callback: F) -> Self
    where
        F: Fn(&Context, &str, &str) + Send + Sync + 'static,
    {
        self.on_error = Some(Arc::new(callback));
        self
    }

    pub async fn add_namespace(&self, name: &str) {
        let mut state = self.state.lock().await;

        new_namespace(&mut state, name);
    }

    pub async fn add_handler(&self, namespace: &str, event: &str, handler: Handler) {
        let mut state = self.state.lock().await;

        new_namespace(&mut state, namespace)
            .handlers
            .insert(event.to_string(), wrap_sync(handler));
    }

    pub fn clone_router(&self) -> Router {
        self.check_ready()
            .unwrap_or_else(|message| panic!("{message}"));

        let server = Arc::new(self.clone());

        Router::new()
            .route("/ws", get(ws_handler))
            .with_state(server)
    }

    pub fn router(self) -> Router {
        self.check_ready()
            .unwrap_or_else(|message| panic!("{message}"));

        let server = Arc::new(self);

        Router::new()
            .route("/ws", get(ws_handler))
            .with_state(server)
    }

    pub async fn shutdown(&self) {
        let mut state = self.state.lock().await;

        for (_, connection) in state.connections.drain() {
            let _ = connection.outbox.send(Out::Close(1001));
        }

        state.sessions.clear();
    }
}

fn new_namespace<'a>(state: &'a mut ServerState, name: &str) -> &'a mut Namespace {
    state
        .namespaces
        .entry(name.to_string())
        .or_insert_with(|| Namespace {
            handlers: HashMap::new(),
            rooms: HashMap::new(),
            members: HashSet::new(),
        })
}

async fn ws_handler(
    websocket: WebSocketUpgrade,
    State(server): State<Arc<Server>>,
    request: axum::extract::Request,
) -> impl IntoResponse {
    let path = request.uri().path().to_string();

    let query = request.uri().query().unwrap_or("").to_string();

    let headers: HashMap<String, String> = request
        .headers()
        .iter()
        .filter_map(|(key, value)| {
            value
                .to_str()
                .ok()
                .map(|value| (key.to_string(), value.to_string()))
        })
        .collect();

    let (mock, max_bytes, allowed_origins) = {
        let state = server.state.lock().await;

        (
            state.options.mock,
            state.options.max_bytes,
            state.options.allowed_origins.clone(),
        )
    };

    // Browsers always send Origin; other clients usually do not.
    if let Some(allowed) = allowed_origins.as_ref()
        && !allowed.is_empty()
        && let Some(origin) = headers.get("origin")
        && !allowed.iter().any(|item| item == origin)
    {
        return axum::response::Response::builder()
            .status(403)
            .body(axum::body::Body::empty())
            .unwrap();
    }

    let login = if mock {
        Login::Mock(serde_json::json!({
            "id": "mock",
            "mock": true,
        }))
    } else if let Some(token) = headers.get("x-rennari-app-token") {
        Login::Header {
            token: token.clone(),
            bearer: headers
                .get("authorization")
                .and_then(|value| parse_bearer(value)),
        }
    } else {
        Login::FirstFrame
    };

    let auth = AuthInfo {
        path,
        query: parse_query(&query),
        headers,
        token: None,
        auth: serde_json::Map::new(),
    };

    websocket
        .max_message_size(max_bytes)
        .max_frame_size(max_bytes)
        .on_upgrade(move |socket| handle_socket(socket, server, auth, login))
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut output = Vec::with_capacity(bytes.len());
    let mut index = 0;

    while index < bytes.len() {
        match bytes[index] {
            b'+' => output.push(b' '),

            b'%' if index + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).ok();

                if let Some(value) = hex.and_then(|hex| u8::from_str_radix(hex, 16).ok()) {
                    output.push(value);
                    index += 2;
                } else {
                    output.push(b'%');
                }
            }

            byte => output.push(byte),
        }

        index += 1;
    }

    String::from_utf8_lossy(&output).into_owned()
}

fn parse_query(query: &str) -> HashMap<String, String> {
    let mut output = HashMap::new();

    for pair in query.split('&') {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));

        if !key.is_empty() {
            output.insert(percent_decode(key), percent_decode(value));
        }
    }

    output
}

fn context(server: &Server, conn_id: i64) -> Context {
    Context {
        server: server.state.clone(),
        conn_id,
        namespace: "/".to_string(),
    }
}

async fn handle_socket(socket: WebSocket, server: Arc<Server>, auth: AuthInfo, login: Login) {
    let (mut sink, mut stream) = socket.split();
    let (tx, mut rx) = mpsc::unbounded_channel::<Out>();

    let mut writer = tokio::spawn(async move {
        while let Some(output) = rx.recv().await {
            match output {
                Out::Frame(bytes) => {
                    if sink.send(Message::Binary(bytes)).await.is_err() {
                        break;
                    }
                }

                Out::Close(code) => {
                    let _ = sink
                        .send(Message::Close(Some(CloseFrame {
                            code,
                            reason: "".into(),
                        })))
                        .await;

                    break;
                }
            }
        }

        let _ = sink.close().await;
    });

    // Login gate: nothing is registered and no handler runs before it succeeds.
    let Some(identity) = authenticate(&mut stream, &server, auth, login).await else {
        let _ = tx.send(Out::Close(4001));
        drop(tx);

        if tokio::time::timeout(Duration::from_secs(1), &mut writer)
            .await
            .is_err()
        {
            writer.abort();
        }

        return;
    };

    let conn_id = {
        let mut state = server.state.lock().await;

        state.next_id += 1;

        let id = state.next_id;
        let session_id = random_session_id();
        let recovery = state.options.recovery;
        let serializer = state.options.serializer;

        state.connections.insert(
            id,
            Connection {
                identity: identity.clone(),
                session_id: session_id.clone(),
                namespaces: ["/".to_string()].into_iter().collect(),
                offset: 0,
                offline: false,
                outbox: tx.clone(),
            },
        );

        if recovery {
            state.sessions.insert(
                session_id.clone(),
                Session {
                    identity: identity.clone(),
                    namespaces: ["/".to_string()].into_iter().collect(),
                    rooms: HashMap::new(),
                    offset: 0,
                    buffered: Vec::new(),
                    conn_id: id,
                    offline: false,
                    generation: 0,
                },
            );

            let frame = Frame::new("rennari_session", serde_json::json!({ "id": session_id }));

            if let Ok(bytes) = encode(&frame, serializer) {
                let _ = tx.send(Out::Frame(bytes));
            }
        }

        if let Some(namespace) = state.namespaces.get_mut("/") {
            namespace.members.insert(id);
        }

        id
    };

    if let Some(callback) = &server.on_connect {
        callback(&context(&server, conn_id), &identity);
    }

    while let Some(message) = stream.next().await {
        let Ok(message) = message else {
            break;
        };

        match message {
            Message::Binary(bytes) => {
                if !on_message(&server, conn_id, &bytes).await {
                    break;
                }
            }

            Message::Close(_) => break,

            _ => {}
        }
    }

    on_close(&server, conn_id).await;

    if let Some(callback) = &server.on_disconnect {
        callback(&context(&server, conn_id), &identity);
    }

    drop(tx);

    if tokio::time::timeout(Duration::from_secs(1), &mut writer)
        .await
        .is_err()
    {
        writer.abort();
    }
}

enum Login {
    Mock(Value),
    Header {
        token: String,
        bearer: Option<String>,
    },
    FirstFrame,
}

/// 32-256 characters from A-Za-z0-9._~- (and not CHANGE_ME).
pub fn valid_token_format(token: &str) -> bool {
    (32..=256).contains(&token.len())
        && token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._~-".contains(&b))
        && token != "CHANGE_ME"
}

/// Constant-time comparison of two app tokens.
pub fn tokens_match(given: &str, expected: &str) -> bool {
    if !valid_token_format(given) || !valid_token_format(expected) {
        return false;
    }

    let a = given.as_bytes();
    let b = expected.as_bytes();
    let mut diff = a.len() ^ b.len();

    for index in 0..a.len().max(b.len()) {
        let x = a.get(index).copied().unwrap_or(0);
        let y = b.get(index).copied().unwrap_or(0);

        diff |= usize::from(x ^ y);
    }

    std::hint::black_box(diff) == 0
}

fn parse_bearer(header: &str) -> Option<String> {
    let mut parts = header.split_whitespace();
    let scheme = parts.next()?;
    let token = parts.next()?;

    if parts.next().is_some() || !scheme.eq_ignore_ascii_case("bearer") {
        return None;
    }

    Some(token.to_string())
}

fn resolve_identity(auth_cb: Option<&AuthCb>, info: &AuthInfo) -> Option<Value> {
    match auth_cb {
        Some(callback) => callback(info),
        None => Some(serde_json::json!({})),
    }
}

async fn authenticate(
    stream: &mut SplitStream<WebSocket>,
    server: &Server,
    mut info: AuthInfo,
    login: Login,
) -> Option<Value> {
    let (expected, auth_cb, serializer, max_bytes, timeout) = {
        let state = server.state.lock().await;

        (
            state.options.app_token.clone(),
            state.options.auth_cb.clone(),
            state.options.serializer,
            state.options.max_bytes,
            state.options.auth_timeout,
        )
    };

    match login {
        Login::Mock(identity) => Some(identity),

        Login::Header { token, bearer } => {
            if !tokens_match(&token, expected.as_deref()?) {
                return None;
            }

            info.token = bearer;
            resolve_identity(auth_cb.as_ref(), &info)
        }

        Login::FirstFrame => {
            let expected = expected?;

            let bytes = tokio::time::timeout(timeout, async {
                loop {
                    match stream.next().await {
                        Some(Ok(Message::Binary(bytes))) => {
                            return Some(bytes);
                        }

                        Some(Ok(Message::Text(text))) if serializer == Serializer::Json => {
                            return Some(text.into_bytes());
                        }

                        Some(Ok(Message::Ping(_) | Message::Pong(_))) => {
                            continue;
                        }

                        _ => return None,
                    }
                }
            })
            .await
            .ok()
            .flatten()?;

            let frame = decode(&bytes, serializer, max_bytes).ok()?;

            if frame.event != "auth" {
                return None;
            }

            let Value::Object(mut fields) = frame.data else {
                return None;
            };

            let Some(Value::String(given)) = fields.remove("app_token") else {
                return None;
            };

            if !tokens_match(&given, &expected) {
                return None;
            }

            info.token = fields
                .get("token")
                .and_then(Value::as_str)
                .map(str::to_owned);
            info.auth = fields;

            resolve_identity(auth_cb.as_ref(), &info)
        }
    }
}

async fn fire_error(server: &Server, conn_id: i64, kind: &str, detail: &str) {
    if let Some(callback) = &server.on_error {
        callback(&context(server, conn_id), kind, detail);
    }
}

async fn close_with(server: &Server, conn_id: i64, code: u16, kind: &str, detail: &str) -> bool {
    fire_error(server, conn_id, kind, detail).await;

    let state = server.state.lock().await;

    if let Some(connection) = state.connections.get(&conn_id) {
        let _ = connection.outbox.send(Out::Close(code));
    }

    false
}

async fn on_message(server: &Server, conn_id: i64, bytes: &[u8]) -> bool {
    let (serializer, max_bytes, mock) = {
        let state = server.state.lock().await;

        (
            state.options.serializer,
            state.options.max_bytes,
            state.options.mock,
        )
    };

    let frame = match decode(bytes, serializer, max_bytes) {
        Ok(frame) => frame,

        Err(error) => {
            return close_with(server, conn_id, 4002, "bad_frame", &error.to_string()).await;
        }
    };

    if frame.event == "rennari_resume" {
        return handle_resume(server, conn_id, &frame.data).await;
    }

    if frame.event == "rennari_nsp" {
        return handle_namespace_join(server, conn_id, &frame.data).await;
    }

    let namespace_name = if frame.namespace.is_empty() {
        "/".to_string()
    } else {
        frame.namespace.clone()
    };

    let (handler, joined) = {
        let state = server.state.lock().await;

        let joined = state
            .connections
            .get(&conn_id)
            .map(|connection| connection.namespaces.contains(&namespace_name))
            .unwrap_or(false);

        let handler = state
            .namespaces
            .get(&namespace_name)
            .and_then(|namespace| namespace.handlers.get(&frame.event).cloned());

        (handler, joined)
    };

    if !joined {
        return close_with(server, conn_id, 4005, "unknown_namespace", &namespace_name).await;
    }

    let Some(handler) = handler else {
        if mock {
            return true;
        }

        return close_with(server, conn_id, 4003, "unknown_event", &frame.event).await;
    };

    let context = Context {
        server: server.state.clone(),
        conn_id,
        namespace: namespace_name.clone(),
    };

    let reply = match tokio::spawn(handler(context, frame.data.clone())).await {
        Ok(reply) => reply,

        Err(error) => {
            return close_with(server, conn_id, 4004, "handler_error", &error.to_string()).await;
        }
    };

    if let Some(reply) = reply {
        send_to_connection(&server.state, conn_id, "reply", &reply, &namespace_name).await;
    }

    if let Some(id) = frame.id {
        send_to_connection(
            &server.state,
            conn_id,
            "rennari_ack",
            &serde_json::json!({ "id": id }),
            "",
        )
        .await;
    }

    true
}

async fn handle_namespace_join(server: &Server, conn_id: i64, data: &Value) -> bool {
    let name = data
        .get("name")
        .and_then(|value| value.as_str())
        .unwrap_or("/")
        .to_string();

    let mut state = server.state.lock().await;

    if !state.namespaces.contains_key(&name) {
        drop(state);

        return close_with(server, conn_id, 4005, "unknown_namespace", &name).await;
    }

    if let Some(connection) = state.connections.get_mut(&conn_id) {
        connection.namespaces.insert(name.clone());
    }

    if let Some(namespace) = state.namespaces.get_mut(&name) {
        namespace.members.insert(conn_id);
    }

    let serializer = state.options.serializer;

    if let Some(connection) = state.connections.get(&conn_id) {
        let frame = Frame::new("rennari_nsp_ok", serde_json::json!({ "name": name }));

        if let Ok(bytes) = encode(&frame, serializer) {
            let _ = connection.outbox.send(Out::Frame(bytes));
        }
    }

    true
}

async fn handle_resume(server: &Server, conn_id: i64, data: &Value) -> bool {
    let mut state = server.state.lock().await;

    if !state.options.recovery {
        drop(state);

        return close_with(server, conn_id, 4006, "recovery_disabled", "").await;
    }

    let session_id = data
        .get("session_id")
        .and_then(|value| value.as_str())
        .unwrap_or("")
        .to_string();

    let offset = data
        .get("offset")
        .and_then(|value| value.as_i64())
        .unwrap_or(-1);

    let serializer = state.options.serializer;

    let identity = state
        .connections
        .get(&conn_id)
        .map(|connection| connection.identity.clone());

    let found = match state.sessions.get(&session_id) {
        Some(session) if session.offline && Some(&session.identity) == identity.as_ref() => Some((
            session.namespaces.clone(),
            session.buffered.clone(),
            session.offset,
            session.conn_id,
        )),

        _ => None,
    };

    let Some((namespaces, buffered, session_offset, old_conn_id)) = found else {
        if let Some(connection) = state.connections.get(&conn_id) {
            let frame = Frame::new(
                "rennari_resume_failed",
                serde_json::json!({
                    "reason": "unknown_session",
                }),
            );

            if let Ok(bytes) = encode(&frame, serializer) {
                let _ = connection.outbox.send(Out::Frame(bytes));
            }
        }

        return true;
    };

    if let Some(old_session_id) = state
        .connections
        .get(&conn_id)
        .map(|connection| connection.session_id.clone())
    {
        state.sessions.remove(&old_session_id);
    }

    if old_conn_id != conn_id {
        rebind_membership(&mut state, old_conn_id, conn_id, &namespaces);

        state.connections.remove(&old_conn_id);
    }

    if let Some(connection) = state.connections.get_mut(&conn_id) {
        connection.session_id = session_id.clone();
        connection.offset = session_offset;

        for namespace in &namespaces {
            connection.namespaces.insert(namespace.clone());
        }
    }

    if let Some(connection) = state.connections.get(&conn_id) {
        for (entry_offset, bytes) in &buffered {
            if *entry_offset > offset {
                let _ = connection.outbox.send(Out::Frame(bytes.clone()));
            }
        }

        let frame = Frame::new(
            "rennari_resumed",
            serde_json::json!({
                "offset": session_offset,
                "session_id": session_id,
            }),
        );

        if let Ok(bytes) = encode(&frame, serializer) {
            let _ = connection.outbox.send(Out::Frame(bytes));
        }
    }

    if let Some(session) = state.sessions.get_mut(&session_id) {
        session.buffered.clear();
        session.conn_id = conn_id;
        session.offline = false;
        session.generation += 1;
    }

    true
}

async fn on_close(server: &Server, conn_id: i64) {
    let mut state = server.state.lock().await;

    let Some(connection) = state.connections.get(&conn_id) else {
        return;
    };

    let namespaces = connection.namespaces.clone();
    let session_id = connection.session_id.clone();

    let recovery = state.options.recovery && state.sessions.contains_key(&session_id);

    if !recovery {
        purge_membership(&mut state, conn_id);
    }

    let window = state.options.recovery_window_secs;
    let shared_state = server.state.clone();

    if recovery && let Some(session) = state.sessions.get_mut(&session_id) {
        // Keep memberships while offline so broadcasts can be buffered.
        session.namespaces = namespaces;
        session.conn_id = conn_id;
        session.offline = true;
        session.generation += 1;

        let generation = session.generation;
        let session_id = session_id.clone();

        if let Some(connection) = state.connections.get_mut(&conn_id) {
            connection.offline = true;
        }

        drop(state);

        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(window)).await;

            let mut state = shared_state.lock().await;

            if let Some(session) = state.sessions.get(&session_id)
                && session.offline
                && session.generation == generation
            {
                let conn_id = session.conn_id;

                state.sessions.remove(&session_id);
                purge_membership(&mut state, conn_id);
                state.connections.remove(&conn_id);
            }
        });

        return;
    }

    state.connections.remove(&conn_id);
}

async fn send_to_connection(
    shared_state: &Arc<Mutex<ServerState>>,
    conn_id: i64,
    event: &str,
    payload: &Value,
    namespace: &str,
) -> bool {
    let mut state = shared_state.lock().await;

    let (session_id, offline) = match state.connections.get(&conn_id) {
        Some(connection) => (connection.session_id.clone(), connection.offline),

        None => return false,
    };

    let recovery = state.options.recovery;
    let serializer = state.options.serializer;

    if !offline {
        let offset = if recovery {
            let mut next = None;

            if let Some(connection) = state.connections.get_mut(&conn_id) {
                connection.offset += 1;
                next = Some(connection.offset);
            }

            if let (Some(offset), Some(session)) = (next, state.sessions.get_mut(&session_id)) {
                session.offset = offset;
            }

            next
        } else {
            None
        };

        let frame = Frame {
            event: event.to_string(),
            data: payload.clone(),
            id: None,
            offset,
            namespace: namespace.to_string(),
        };

        let Ok(bytes) = encode(&frame, serializer) else {
            return false;
        };

        return match state.connections.get(&conn_id) {
            Some(connection) => connection.outbox.send(Out::Frame(bytes)).is_ok(),

            None => false,
        };
    }

    if !recovery {
        return false;
    }

    let limit = state.options.recovery_buffer_limit;

    let mut overflow = false;
    let mut queued = false;

    if let Some(session) = state.sessions.get_mut(&session_id) {
        if session.buffered.len() >= limit {
            overflow = true;
        } else {
            session.offset += 1;

            let offset = session.offset;

            let frame = Frame {
                event: event.to_string(),
                data: payload.clone(),
                id: None,
                offset: Some(offset),
                namespace: namespace.to_string(),
            };

            if let Ok(bytes) = encode(&frame, serializer) {
                session.buffered.push((offset, bytes));
                queued = true;
            }
        }
    }

    if overflow {
        state.sessions.remove(&session_id);
        purge_membership(&mut state, conn_id);
        state.connections.remove(&conn_id);
    }

    queued
}

fn purge_membership(state: &mut ServerState, conn_id: i64) {
    let namespaces: Vec<String> = state
        .connections
        .get(&conn_id)
        .map(|connection| connection.namespaces.iter().cloned().collect())
        .unwrap_or_default();

    for name in namespaces {
        if let Some(namespace) = state.namespaces.get_mut(&name) {
            namespace.members.remove(&conn_id);

            for members in namespace.rooms.values_mut() {
                members.remove(&conn_id);
            }

            namespace.rooms.retain(|_, members| !members.is_empty());
        }
    }
}

fn rebind_membership(
    state: &mut ServerState,
    old_conn_id: i64,
    new_conn_id: i64,
    namespaces: &HashSet<String>,
) {
    for name in namespaces {
        if let Some(namespace) = state.namespaces.get_mut(name) {
            if namespace.members.remove(&old_conn_id) {
                namespace.members.insert(new_conn_id);
            }

            for members in namespace.rooms.values_mut() {
                if members.remove(&old_conn_id) {
                    members.insert(new_conn_id);
                }
            }
        }
    }
}

fn random_session_id() -> String {
    let mut bytes = [0u8; 16];

    rand::thread_rng().fill_bytes(&mut bytes);

    hex::encode(bytes)
}

impl Context {
    pub fn conn_id(&self) -> i64 {
        self.conn_id
    }

    pub async fn join(&self, room: &str) {
        let mut state = self.server.lock().await;

        if let Some(namespace) = state.namespaces.get_mut(&self.namespace)
            && namespace.members.contains(&self.conn_id)
        {
            namespace
                .rooms
                .entry(room.to_string())
                .or_default()
                .insert(self.conn_id);
        }
    }

    pub async fn leave(&self, room: &str) {
        let mut state = self.server.lock().await;

        if let Some(namespace) = state.namespaces.get_mut(&self.namespace)
            && let Some(members) = namespace.rooms.get_mut(room)
        {
            members.remove(&self.conn_id);

            if members.is_empty() {
                namespace.rooms.remove(room);
            }
        }
    }

    pub async fn members_of(&self, room: &str) -> Vec<i64> {
        let state = self.server.lock().await;

        state
            .namespaces
            .get(&self.namespace)
            .and_then(|namespace| namespace.rooms.get(room))
            .map(|members| {
                let mut members: Vec<i64> = members.iter().copied().collect();

                members.sort();
                members
            })
            .unwrap_or_default()
    }

    pub async fn rooms(&self) -> Vec<String> {
        let state = self.server.lock().await;

        state
            .namespaces
            .get(&self.namespace)
            .map(|namespace| {
                let mut rooms: Vec<String> = namespace
                    .rooms
                    .iter()
                    .filter(|(_, members)| members.contains(&self.conn_id))
                    .map(|(room, _)| room.clone())
                    .collect();

                rooms.sort();
                rooms
            })
            .unwrap_or_default()
    }

    pub async fn identity(&self) -> Value {
        let state = self.server.lock().await;

        state
            .connections
            .get(&self.conn_id)
            .map(|connection| connection.identity.clone())
            .unwrap_or(Value::Null)
    }

    pub async fn close(&self, code: u16) {
        let state = self.server.lock().await;

        if let Some(connection) = state.connections.get(&self.conn_id) {
            let _ = connection.outbox.send(Out::Close(code));
        }
    }

    pub async fn send_to_self(&self, event: &str, payload: &Value) -> bool {
        send_to_connection(&self.server, self.conn_id, event, payload, &self.namespace).await
    }

    pub async fn send_to(&self, conn_id: i64, event: &str, payload: &Value) -> bool {
        send_to_connection(&self.server, conn_id, event, payload, &self.namespace).await
    }

    pub async fn broadcast(&self, event: &str, payload: &Value) -> usize {
        let members: Vec<i64> = {
            let state = self.server.lock().await;

            state
                .namespaces
                .get(&self.namespace)
                .map(|namespace| namespace.members.iter().copied().collect())
                .unwrap_or_default()
        };

        let mut count = 0;

        for conn_id in members {
            if send_to_connection(&self.server, conn_id, event, payload, &self.namespace).await {
                count += 1;
            }
        }

        count
    }

    pub async fn broadcast_to_room(&self, room: &str, event: &str, payload: &Value) -> usize {
        let members = self.members_of(room).await;
        let mut count = 0;

        for conn_id in members {
            if send_to_connection(&self.server, conn_id, event, payload, &self.namespace).await {
                count += 1;
            }
        }

        count
    }
}

#[cfg(test)]
mod auth_tests {
    use super::*;

    const TOKEN: &str = "test-only-application-token-1234567890";

    #[test]
    fn token_format() {
        assert!(valid_token_format(TOKEN));
        assert!(!valid_token_format("short"));
        assert!(!valid_token_format("CHANGE_ME"));
        assert!(!valid_token_format(&"a".repeat(257)));
        assert!(!valid_token_format(&format!("{TOKEN} ")));
    }

    #[test]
    fn token_comparison() {
        assert!(tokens_match(TOKEN, TOKEN));
        assert!(!tokens_match(
            TOKEN,
            "test-only-application-token-1234567891"
        ));
        assert!(!tokens_match("short", TOKEN));
    }

    #[test]
    fn bearer_parsing() {
        assert_eq!(parse_bearer("Bearer abc").as_deref(), Some("abc"));
        assert_eq!(parse_bearer("bearer abc").as_deref(), Some("abc"));
        assert!(parse_bearer("Basic abc").is_none());
        assert!(parse_bearer("Bearer a b").is_none());
        assert!(parse_bearer("Bearer").is_none());
    }
}
