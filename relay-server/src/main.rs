use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Query, State,
    },
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::get,
    Json, Router,
};
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use std::{collections::HashMap, env, net::SocketAddr, path::PathBuf, sync::Arc, time::Duration};
use tokio::{
    net::TcpListener,
    sync::{oneshot, Mutex},
};
use tower_http::{
    cors::CorsLayer,
    services::{ServeDir, ServeFile},
};
use tracing::{info, warn};

#[derive(Clone)]
struct AppState {
    sessions: Arc<Mutex<HashMap<String, HostSlot>>>,
    token: Option<String>,
}

struct HostSlot {
    code: String,
    client: oneshot::Sender<WebSocket>,
}

#[derive(Debug, Deserialize)]
struct HostQuery {
    session: Option<String>,
    code: String,
    token: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ClientQuery {
    session: Option<String>,
    code: String,
    token: Option<String>,
}

#[derive(Debug)]
struct Args {
    bind: SocketAddr,
    token: Option<String>,
    web_root: PathBuf,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(env::var("RUST_LOG").unwrap_or_else(|_| "info".to_owned()))
        .init();
    let args = Args::parse();
    let index = args.web_root.join("index.html");
    let static_service = ServeDir::new(&args.web_root).not_found_service(ServeFile::new(index));
    let state = AppState {
        sessions: Arc::new(Mutex::new(HashMap::new())),
        token: args.token,
    };
    let router = Router::new()
        .route("/health", get(health))
        .route("/relay-host/:session", get(host_upgrade))
        .route("/relay/:session", get(client_upgrade))
        .fallback_service(static_service)
        .layer(CorsLayer::permissive())
        .with_state(state);
    let listener = TcpListener::bind(args.bind).await?;
    info!("坤坤远程公网中继已启动 http://{}", listener.local_addr()?);
    axum::serve(listener, router).await?;
    Ok(())
}

async fn health() -> impl IntoResponse {
    Json(serde_json::json!({"ok": true, "service": "kunkun-remote-relay"}))
}

async fn host_upgrade(
    ws: WebSocketUpgrade,
    axum::extract::Path(path_session): axum::extract::Path<String>,
    Query(query): Query<HostQuery>,
    State(state): State<AppState>,
) -> Response {
    let session = query
        .session
        .clone()
        .unwrap_or_else(|| path_session.clone());
    if session != path_session || !valid_token(&state, query.token.as_deref()) {
        return (StatusCode::UNAUTHORIZED, "中继认证失败").into_response();
    }
    ws.on_upgrade(move |socket| host_session(socket, session, query.code, state))
}

async fn client_upgrade(
    ws: WebSocketUpgrade,
    axum::extract::Path(path_session): axum::extract::Path<String>,
    Query(query): Query<ClientQuery>,
    State(state): State<AppState>,
) -> Response {
    let session = query
        .session
        .clone()
        .unwrap_or_else(|| path_session.clone());
    if session != path_session || !valid_token(&state, query.token.as_deref()) {
        return (StatusCode::UNAUTHORIZED, "中继认证失败").into_response();
    }
    ws.on_upgrade(move |socket| client_session(socket, session, query.code, state))
}

fn valid_token(state: &AppState, provided: Option<&str>) -> bool {
    match state.token.as_deref() {
        Some(expected) => provided == Some(expected),
        None => true,
    }
}

async fn host_session(socket: WebSocket, session: String, code: String, state: AppState) {
    let (sender, receiver) = oneshot::channel();
    {
        let mut sessions = state.sessions.lock().await;
        sessions.insert(
            session.clone(),
            HostSlot {
                code,
                client: sender,
            },
        );
    }
    info!("主机已注册公网会话 {}", session);
    match tokio::time::timeout(Duration::from_secs(900), receiver).await {
        Ok(Ok(client)) => proxy(socket, client).await,
        Ok(Err(_)) => warn!("公网会话 {} 的控制端已取消", session),
        Err(_) => {
            state.sessions.lock().await.remove(&session);
            warn!("公网会话 {} 等待控制端超时", session);
        }
    }
}

async fn client_session(socket: WebSocket, session: String, code: String, state: AppState) {
    let slot = {
        let mut sessions = state.sessions.lock().await;
        let Some(existing) = sessions.get(&session) else {
            drop(sessions);
            send_error(socket, "主机不在线").await;
            return;
        };
        if existing.code != code {
            drop(sessions);
            send_error(socket, "配对码错误").await;
            return;
        }
        sessions
            .remove(&session)
            .expect("session exists after validation")
    };
    if slot.client.send(socket).is_err() {
        warn!("公网会话 {} 无法交付控制端", session);
    } else {
        info!("公网会话 {} 已配对", session);
    }
}

async fn send_error(mut socket: WebSocket, message: &str) {
    let _ = socket
        .send(Message::Text(
            serde_json::json!({"kind":"error","message":message})
                .to_string()
                .into(),
        ))
        .await;
    let _ = socket.send(Message::Close(None)).await;
}

async fn proxy(host: WebSocket, client: WebSocket) {
    let (mut host_tx, mut host_rx) = host.split();
    let (mut client_tx, mut client_rx) = client.split();
    loop {
        tokio::select! {
            message = host_rx.next() => match message {
                Some(Ok(message)) => if client_tx.send(message).await.is_err() { break },
                _ => break,
            },
            message = client_rx.next() => match message {
                Some(Ok(message)) => if host_tx.send(message).await.is_err() { break },
                _ => break,
            },
        }
    }
}

impl Args {
    fn parse() -> Self {
        let mut bind = SocketAddr::from(([0, 0, 0, 0], 24801));
        let mut token = env::var("KUNKUN_RELAY_TOKEN").ok();
        let mut web_root = PathBuf::from("../web");
        let mut args = env::args().skip(1);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--bind" => {
                    if let Some(value) = args.next() {
                        bind = value.parse().unwrap_or(bind);
                    }
                }
                "--token" => token = args.next(),
                "--web-root" => {
                    if let Some(value) = args.next() {
                        web_root = PathBuf::from(value);
                    }
                }
                "--help" | "-h" => {
                    println!("kunkun-remote-relay [--bind 0.0.0.0:24801] [--token SECRET] [--web-root ../web]");
                    std::process::exit(0);
                }
                _ => warn!("忽略未知参数 {}", arg),
            }
        }
        Self {
            bind,
            token,
            web_root,
        }
    }
}
