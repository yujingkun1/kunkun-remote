use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Query, State,
    },
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, get_service},
    Json, Router,
};
use enigo::{Button, Coordinate, Direction, Enigo, Key, Keyboard, Mouse, Settings};
use futures_util::{SinkExt, StreamExt};
use image::{codecs::jpeg::JpegEncoder, ImageEncoder};
use rand::Rng;
use serde::{Deserialize, Serialize};
use std::{env, net::SocketAddr, path::PathBuf, sync::Arc, time::Duration};
use tokio::{
    net::TcpListener,
    sync::{broadcast, Mutex},
    time::{interval, MissedTickBehavior},
};
use tokio_tungstenite::{connect_async, tungstenite::Message as RelayMessage};
use tower_http::{
    cors::CorsLayer,
    services::{ServeDir, ServeFile},
};
use tracing::{error, info, warn};
use xcap::Monitor;

const DEFAULT_PORT: u16 = 24800;
const FRAME_CHANNEL_CAPACITY: usize = 2;

#[derive(Clone)]
struct AppState {
    code: String,
    port: u16,
    tx: broadcast::Sender<Vec<u8>>,
    stats: Arc<Mutex<Stats>>,
    config: CaptureConfig,
}

#[derive(Default)]
struct Stats {
    connected: usize,
    sent_frames: u64,
    rejected: u64,
}

#[derive(Clone, Copy)]
struct CaptureConfig {
    fps: u64,
    jpeg_quality: u8,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum InputEvent {
    Move { x: f32, y: f32 },
    Button { button: String, pressed: bool },
    Scroll { dx: f32, dy: f32 },
    Key { key: String, pressed: bool },
    Text { text: String },
}

#[derive(Debug, Serialize)]
struct StatusResponse {
    name: String,
    code: String,
    port: u16,
    fps: u64,
    jpeg_quality: u8,
    connected: usize,
}

#[derive(Debug, Deserialize)]
struct WsQuery {
    code: Option<String>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(env::var("RUST_LOG").unwrap_or_else(|_| "info".to_owned()))
        .init();

    let args = Args::parse();
    let code = args.code.unwrap_or_else(generate_pair_code);
    let (tx, _) = broadcast::channel(FRAME_CHANNEL_CAPACITY);
    let state = AppState {
        code: code.clone(),
        port: 0,
        tx,
        stats: Arc::new(Mutex::new(Stats::default())),
        config: CaptureConfig {
            fps: env_u64("KUNKUN_FPS", 20).clamp(1, 60),
            jpeg_quality: env_u8("KUNKUN_JPEG_QUALITY", 82).clamp(30, 95),
        },
    };

    let bind = args.bind;
    let listener = TcpListener::bind(bind).await?;
    let addr = listener.local_addr()?;
    let state = AppState {
        port: addr.port(),
        ..state
    };
    let ip = local_ip_address::local_ip().unwrap_or_else(|_| "127.0.0.1".parse().unwrap());
    let name = hostname::get()
        .ok()
        .and_then(|value| value.into_string().ok())
        .unwrap_or_else(|| "此电脑".to_owned());

    let static_root = args
        .web_root
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../web"));
    let index_file = static_root.join("index.html");
    let static_service =
        get_service(ServeDir::new(&static_root).not_found_service(ServeFile::new(&index_file)));

    let router = Router::new()
        .route("/health", get(health))
        .route("/api/status", get(status))
        .route("/ws", get(websocket))
        .fallback_service(static_service)
        .layer(CorsLayer::permissive())
        .with_state(state.clone());

    info!("坤坤远程主机已启动");
    info!("本机地址 http://{}:{}", ip, addr.port());
    info!("设备名称 {}", name);
    info!("配对码 {}", code);
    info!(
        "画面参数 {} FPS / JPEG {}",
        state.config.fps, state.config.jpeg_quality
    );
    info!("静态资源 {}", static_root.display());

    tokio::spawn(capture_loop(state.clone()));
    if let Some(relay_url) = args.relay {
        tokio::spawn(relay_loop(relay_url, state.clone()));
    }
    axum::serve(listener, router).await?;
    Ok(())
}

struct Args {
    bind: SocketAddr,
    code: Option<String>,
    web_root: Option<PathBuf>,
    relay: Option<String>,
}

impl Args {
    fn parse() -> Self {
        let mut bind = SocketAddr::from(([0, 0, 0, 0], DEFAULT_PORT));
        let mut code = None;
        let mut web_root = None;
        let mut relay = None;
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--bind" => {
                    if let Some(value) = args.next() {
                        bind = value.parse().unwrap_or(bind);
                    }
                }
                "--code" => code = args.next(),
                "--web-root" => web_root = args.next().map(PathBuf::from),
                "--relay" => relay = args.next(),
                "--help" | "-h" => {
                    println!("kunkun-remote-host [--bind 0.0.0.0:24800] [--code 123456] [--web-root ./web] [--relay ws://relay/relay-host/session?token=secret]");
                    std::process::exit(0);
                }
                _ => warn!("忽略未知参数 {}", arg),
            }
        }
        Self {
            bind,
            code,
            web_root,
            relay,
        }
    }
}

async fn relay_loop(relay_url: String, state: AppState) {
    let mut url = match url::Url::parse(&relay_url) {
        Ok(url) => url,
        Err(err) => {
            warn!("公网中继地址无效 {}: {}", relay_url, err);
            return;
        }
    };
    url.query_pairs_mut().append_pair("code", &state.code);
    let target = url.to_string();
    loop {
        info!("正在连接公网中继 {}", target);
        match connect_async(&target).await {
            Ok((socket, _)) => {
                info!("公网中继已连接");
                relay_client_session(socket, state.clone()).await;
                warn!("公网中继连接已断开，3 秒后重连");
            }
            Err(err) => warn!("公网中继连接失败 {}，3 秒后重试", err),
        }
        tokio::time::sleep(Duration::from_secs(3)).await;
    }
}

async fn relay_client_session<S>(socket: tokio_tungstenite::WebSocketStream<S>, state: AppState)
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
{
    let mut rx = state.tx.subscribe();
    let (mut sender, mut receiver) = socket.split();
    let hello = serde_json::json!({
        "kind": "hello",
        "name": hostname::get().ok().and_then(|v| v.into_string().ok()).unwrap_or_else(|| "此电脑".to_owned()),
        "fps": state.config.fps,
        "quality": state.config.jpeg_quality,
    });
    if sender
        .send(RelayMessage::Text(hello.to_string().into()))
        .await
        .is_err()
    {
        return;
    }
    loop {
        tokio::select! {
            frame = rx.recv() => match frame {
                Ok(bytes) => {
                    if sender.send(RelayMessage::Binary(bytes.into())).await.is_err() { break; }
                    let mut stats = state.stats.lock().await;
                    stats.sent_frames += 1;
                }
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                Err(_) => break,
            },
            incoming = receiver.next() => match incoming {
                Some(Ok(RelayMessage::Text(text))) => {
                    if let Err(err) = handle_input(&text).await { warn!("公网输入事件失败 {}", err); }
                }
                Some(Ok(RelayMessage::Ping(value))) => {
                    if sender.send(RelayMessage::Pong(value)).await.is_err() { break; }
                }
                Some(Ok(RelayMessage::Close(_))) | None => break,
                Some(Ok(_)) => {}
                Some(Err(err)) => { warn!("公网中继 WebSocket 错误 {}", err); break; }
            }
        }
    }
}

fn generate_pair_code() -> String {
    let mut rng = rand::rng();
    format!("{:06}", rng.random_range(0..=999_999))
}

fn env_u64(name: &str, fallback: u64) -> u64 {
    env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(fallback)
}

fn env_u8(name: &str, fallback: u8) -> u8 {
    env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(fallback)
}

async fn health() -> impl IntoResponse {
    Json(serde_json::json!({"ok": true, "service": "kunkun-remote-host"}))
}

async fn status(State(state): State<AppState>) -> impl IntoResponse {
    let stats = state.stats.lock().await;
    let name = hostname::get()
        .ok()
        .and_then(|value| value.into_string().ok())
        .unwrap_or_else(|| "此电脑".to_owned());
    Json(StatusResponse {
        name,
        code: state.code.clone(),
        port: state.port,
        fps: state.config.fps,
        jpeg_quality: state.config.jpeg_quality,
        connected: stats.connected,
    })
}

async fn websocket(
    ws: WebSocketUpgrade,
    Query(query): Query<WsQuery>,
    State(state): State<AppState>,
) -> Response {
    if query.code.as_deref() != Some(state.code.as_str()) {
        let mut stats = state.stats.lock().await;
        stats.rejected += 1;
        return (StatusCode::UNAUTHORIZED, "配对码错误").into_response();
    }
    ws.on_upgrade(move |socket| client_session(socket, state))
}

async fn client_session(socket: WebSocket, state: AppState) {
    let mut rx = state.tx.subscribe();
    let (mut sender, mut receiver) = socket.split();
    {
        let mut stats = state.stats.lock().await;
        stats.connected += 1;
    }

    let hello = serde_json::json!({
        "kind": "hello",
        "name": hostname::get().ok().and_then(|v| v.into_string().ok()).unwrap_or_else(|| "此电脑".to_owned()),
        "fps": state.config.fps,
        "quality": state.config.jpeg_quality,
    });
    if sender
        .send(Message::Text(hello.to_string().into()))
        .await
        .is_err()
    {
        decrement_connections(&state).await;
        return;
    }

    loop {
        tokio::select! {
            frame = rx.recv() => {
                match frame {
                    Ok(bytes) => {
                        if sender.send(Message::Binary(bytes.into())).await.is_err() {
                            break;
                        }
                        let mut stats = state.stats.lock().await;
                        stats.sent_frames += 1;
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(_) => break,
                }
            }
            incoming = receiver.next() => {
                match incoming {
                    Some(Ok(Message::Text(text))) => {
                        if let Err(err) = handle_input(&text).await {
                            warn!("输入事件失败 {}", err);
                        }
                    }
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Ok(Message::Ping(value))) => {
                        if sender.send(Message::Pong(value)).await.is_err() { break; }
                    }
                    Some(Ok(_)) => {}
                    Some(Err(err)) => {
                        warn!("WebSocket 错误 {}", err);
                        break;
                    }
                }
            }
        }
    }
    decrement_connections(&state).await;
}

async fn decrement_connections(state: &AppState) {
    let mut stats = state.stats.lock().await;
    stats.connected = stats.connected.saturating_sub(1);
}

async fn capture_loop(state: AppState) {
    let mut ticker = interval(Duration::from_millis(1000 / state.config.fps.max(1)));
    ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);
    loop {
        ticker.tick().await;
        let tx = state.tx.clone();
        let quality = state.config.jpeg_quality;
        let result = tokio::task::spawn_blocking(move || capture_jpeg(quality)).await;
        match result {
            Ok(Ok(frame)) => {
                let _ = tx.send(frame);
            }
            Ok(Err(err)) => warn!("屏幕采集失败 {}", err),
            Err(err) => error!("屏幕采集线程失败 {}", err),
        }
    }
}

fn capture_jpeg(quality: u8) -> anyhow::Result<Vec<u8>> {
    let monitors = Monitor::all().map_err(|err| anyhow::anyhow!(err.to_string()))?;
    let monitor = monitors
        .iter()
        .find(|monitor| monitor.is_primary().unwrap_or(false))
        .or_else(|| monitors.first())
        .ok_or_else(|| anyhow::anyhow!("没有找到可用显示器"))?;
    let image = monitor
        .capture_image()
        .map_err(|err| anyhow::anyhow!(err.to_string()))?;
    let mut rgb = Vec::with_capacity((image.width() * image.height() * 3) as usize);
    for pixel in image.as_raw().chunks_exact(4) {
        rgb.extend_from_slice(&pixel[..3]);
    }
    let mut bytes = Vec::with_capacity((image.width() * image.height() / 3) as usize);
    let encoder = JpegEncoder::new_with_quality(&mut bytes, quality);
    encoder.write_image(
        &rgb,
        image.width(),
        image.height(),
        image::ExtendedColorType::Rgb8,
    )?;
    Ok(bytes)
}

async fn handle_input(payload: &str) -> anyhow::Result<()> {
    let event: InputEvent = serde_json::from_str(payload)?;
    tokio::task::spawn_blocking(move || apply_input(event))
        .await
        .map_err(|err| anyhow::anyhow!(err.to_string()))??;
    Ok(())
}

fn apply_input(event: InputEvent) -> anyhow::Result<()> {
    let mut enigo =
        Enigo::new(&Settings::default()).map_err(|err| anyhow::anyhow!(err.to_string()))?;
    match event {
        InputEvent::Move { x, y } => {
            let monitors = Monitor::all().map_err(|err| anyhow::anyhow!(err.to_string()))?;
            let monitor = monitors
                .iter()
                .find(|monitor| monitor.is_primary().unwrap_or(false))
                .or_else(|| monitors.first())
                .ok_or_else(|| anyhow::anyhow!("没有找到可用显示器"))?;
            let width = monitor.width()? as f32;
            let height = monitor.height()? as f32;
            let px = (x.clamp(0.0, 1.0) * width) as i32;
            let py = (y.clamp(0.0, 1.0) * height) as i32;
            enigo
                .move_mouse(px, py, Coordinate::Abs)
                .map_err(|err| anyhow::anyhow!(err.to_string()))?;
        }
        InputEvent::Button { button, pressed } => {
            let button = match button.as_str() {
                "right" => Button::Right,
                "middle" => Button::Middle,
                _ => Button::Left,
            };
            let direction = if pressed {
                Direction::Press
            } else {
                Direction::Release
            };
            enigo
                .button(button, direction)
                .map_err(|err| anyhow::anyhow!(err.to_string()))?;
        }
        InputEvent::Scroll { dx, dy } => {
            if dy.abs() > 0.01 {
                enigo
                    .scroll(dy.round() as i32, enigo::Axis::Vertical)
                    .map_err(|err| anyhow::anyhow!(err.to_string()))?;
            }
            if dx.abs() > 0.01 {
                enigo
                    .scroll(dx.round() as i32, enigo::Axis::Horizontal)
                    .map_err(|err| anyhow::anyhow!(err.to_string()))?;
            }
        }
        InputEvent::Text { text } => {
            enigo
                .text(&text)
                .map_err(|err| anyhow::anyhow!(err.to_string()))?;
        }
        InputEvent::Key { key, pressed } => {
            let key = map_key(&key);
            let direction = if pressed {
                Direction::Press
            } else {
                Direction::Release
            };
            enigo
                .key(key, direction)
                .map_err(|err| anyhow::anyhow!(err.to_string()))?;
        }
    }
    Ok(())
}

fn map_key(value: &str) -> Key {
    match value {
        "Enter" => Key::Return,
        "Escape" => Key::Escape,
        "Backspace" => Key::Backspace,
        "Tab" => Key::Tab,
        "Space" => Key::Space,
        "ArrowUp" => Key::UpArrow,
        "ArrowDown" => Key::DownArrow,
        "ArrowLeft" => Key::LeftArrow,
        "ArrowRight" => Key::RightArrow,
        "Delete" => Key::Delete,
        "Home" => Key::Home,
        "End" => Key::End,
        "PageUp" => Key::PageUp,
        "PageDown" => Key::PageDown,
        "Control" => Key::Control,
        "Alt" => Key::Alt,
        "Shift" => Key::Shift,
        "Meta" => Key::Meta,
        "F1" => Key::F1,
        "F2" => Key::F2,
        "F3" => Key::F3,
        "F4" => Key::F4,
        "F5" => Key::F5,
        "F6" => Key::F6,
        "F7" => Key::F7,
        "F8" => Key::F8,
        "F9" => Key::F9,
        "F10" => Key::F10,
        "F11" => Key::F11,
        "F12" => Key::F12,
        value => value.chars().next().map(Key::Unicode).unwrap_or(Key::Space),
    }
}
