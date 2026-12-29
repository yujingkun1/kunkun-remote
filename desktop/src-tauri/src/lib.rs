use rand::Rng;
use serde::Serialize;
use std::{
    net::UdpSocket,
    path::{Path, PathBuf},
    process::{Child, Command},
    sync::Mutex,
};
use tauri::{AppHandle, Manager, State};

#[derive(Default)]
struct HostProcess(Mutex<Option<Child>>);

#[derive(Serialize)]
struct HostLaunch {
    started: bool,
    executable: String,
    address: String,
    code: String,
    message: String,
}

#[tauri::command]
fn platform_info() -> String {
    format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}

#[tauri::command]
fn start_host(
    app: AppHandle,
    process: State<'_, HostProcess>,
    relay_url: Option<String>,
    relay_session: Option<String>,
    relay_token: Option<String>,
) -> Result<HostLaunch, String> {
    let mut slot = process
        .0
        .lock()
        .map_err(|_| "无法锁定主机进程".to_owned())?;
    if slot.is_some() {
        return Ok(HostLaunch {
            started: false,
            executable: "kunkun-remote-host".into(),
            address: "http://127.0.0.1:24800".into(),
            code: String::new(),
            message: "主机服务已经运行".into(),
        });
    }
    let executable = host_executable(&app)?;
    let code = generate_pair_code();
    let web_root = host_web_root(&app);
    let relay = build_relay_host_url(
        relay_url.as_deref(),
        relay_session.as_deref(),
        relay_token.as_deref(),
    )?;
    let address = relay
        .as_ref()
        .and_then(|value| relay_client_address(value, relay_session.as_deref()))
        .unwrap_or_else(local_host_address);
    let mut command = Command::new(&executable);
    command
        .arg("--bind")
        .arg("0.0.0.0:24800")
        .arg("--code")
        .arg(&code)
        .arg("--web-root")
        .arg(&web_root);
    if let Some(relay) = &relay {
        command.arg("--relay").arg(relay);
    }
    let child = command
        .spawn()
        .map_err(|err| format!("无法启动主机服务 {}: {}", executable.display(), err))?;
    *slot = Some(child);
    Ok(HostLaunch {
        started: true,
        executable: executable.display().to_string(),
        address,
        code,
        message: "主机服务已启动，连接信息已经填入当前设备".into(),
    })
}

#[tauri::command]
fn stop_host(process: State<'_, HostProcess>) -> Result<(), String> {
    let mut slot = process
        .0
        .lock()
        .map_err(|_| "无法锁定主机进程".to_owned())?;
    if let Some(mut child) = slot.take() {
        child.kill().map_err(|err| err.to_string())?;
    }
    Ok(())
}

fn host_executable(app: &AppHandle) -> Result<PathBuf, String> {
    let name = if cfg!(windows) {
        "kunkun-remote-host.exe"
    } else {
        "kunkun-remote-host"
    };
    let mut candidates = Vec::new();
    if let Ok(resource_dir) = app.path().resource_dir() {
        if let Some(path) = find_resource_file(&resource_dir, name) {
            candidates.push(path);
        }
    }
    let source_target = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../host-agent/target");
    candidates.push(source_target.join("release").join(name));
    candidates.push(source_target.join("debug").join(name));

    candidates
        .into_iter()
        .find(|path| path.is_file())
        .ok_or_else(|| "找不到 kunkun-remote-host，请先执行 npm run build:host".to_owned())
}

fn host_web_root(app: &AppHandle) -> PathBuf {
    if let Ok(resource_dir) = app.path().resource_dir() {
        if let Some(bundled) = find_resource_dir(&resource_dir, "web") {
            return bundled;
        }
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../web")
}

fn find_resource_file(root: &Path, name: &str) -> Option<PathBuf> {
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        let entries = std::fs::read_dir(directory).ok()?;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() && path.file_name().and_then(|value| value.to_str()) == Some(name) {
                return Some(path);
            }
            if path.is_dir() {
                pending.push(path);
            }
        }
    }
    None
}

fn find_resource_dir(root: &Path, name: &str) -> Option<PathBuf> {
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        let entries = std::fs::read_dir(&directory).ok()?;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() && path.file_name().and_then(|value| value.to_str()) == Some(name) {
                return Some(path);
            }
            if path.is_dir() {
                pending.push(path);
            }
        }
    }
    None
}

fn generate_pair_code() -> String {
    let mut rng = rand::rng();
    format!("{:06}", rng.random_range(0..=999_999))
}

fn local_host_address() -> String {
    let fallback = "http://127.0.0.1:24800".to_owned();
    let socket = UdpSocket::bind("0.0.0.0:0").ok();
    let Some(socket) = socket else {
        return fallback;
    };
    if socket.connect("8.8.8.8:80").is_err() {
        return fallback;
    }
    socket
        .local_addr()
        .map(|address| format!("http://{}:24800", address.ip()))
        .unwrap_or(fallback)
}

fn build_relay_host_url(
    base: Option<&str>,
    session: Option<&str>,
    token: Option<&str>,
) -> Result<Option<String>, String> {
    let (Some(base), Some(session)) = (
        base.filter(|value| !value.trim().is_empty()),
        session.filter(|value| !value.trim().is_empty()),
    ) else {
        return Ok(None);
    };
    let mut url =
        url::Url::parse(base.trim()).map_err(|err| format!("公网中继地址无效: {}", err))?;
    let scheme = match url.scheme() {
        "http" => "ws".to_owned(),
        "https" => "wss".to_owned(),
        "ws" | "wss" => url.scheme().to_owned(),
        _ => return Err("公网中继地址必须使用 http、https、ws 或 wss".into()),
    };
    url.set_scheme(&scheme)
        .map_err(|_| "无法设置公网中继协议".to_owned())?;
    let prefix = url.path().trim_end_matches('/').to_owned();
    let relay_path = if prefix.is_empty() {
        format!("/relay-host/{}", session.trim())
    } else {
        format!("{}/relay-host/{}", prefix, session.trim())
    };
    url.set_path(&relay_path);
    url.query_pairs_mut()
        .clear()
        .append_pair("session", session.trim());
    if let Some(token) = token.filter(|value| !value.trim().is_empty()) {
        url.query_pairs_mut().append_pair("token", token.trim());
    }
    Ok(Some(url.to_string()))
}

fn relay_client_address(relay_host_url: &str, session: Option<&str>) -> Option<String> {
    let session = session?.trim();
    let mut url = url::Url::parse(relay_host_url).ok()?;
    let scheme = match url.scheme() {
        "ws" => "http",
        "wss" => "https",
        _ => return None,
    };
    url.set_scheme(scheme).ok()?;
    let suffix = format!("/relay-host/{}", session);
    let prefix = url.path().strip_suffix(&suffix).unwrap_or("");
    let client_path = if prefix.is_empty() {
        format!("/relay/{}", session)
    } else {
        format!("{}/relay/{}", prefix, session)
    };
    let token = url
        .query_pairs()
        .find(|(key, _)| key == "token")
        .map(|(_, value)| value.into_owned());
    url.set_path(&client_path);
    url.set_query(None);
    if let Some(token) = token {
        url.query_pairs_mut().append_pair("token", &token);
    }
    Some(url.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(HostProcess::default())
        .invoke_handler(tauri::generate_handler![
            platform_info,
            start_host,
            stop_host
        ])
        .run(tauri::generate_context!())
        .expect("坤坤远程启动失败");
}
