use serde::Serialize;
use std::{
    net::UdpSocket,
    path::{Path, PathBuf},
    process::{Child, Command},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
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
fn start_host(app: AppHandle, process: State<'_, HostProcess>) -> Result<HostLaunch, String> {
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
    let address = local_host_address();
    let child = Command::new(&executable)
        .arg("--bind")
        .arg("0.0.0.0:24800")
        .arg("--code")
        .arg(&code)
        .arg("--web-root")
        .arg(&web_root)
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
    let ticks = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_nanos())
        .unwrap_or_default();
    format!("{:06}", (ticks % 1_000_000) as u32)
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
