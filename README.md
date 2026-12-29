# 坤坤远程 KunKun Remote

坤坤远程是一个面向个人自托管场景的跨平台远程桌面工程。桌面主机运行 Rust Host Agent，手机、平板和另一台电脑使用响应式 PWA 连接。桌面端还提供 Tauri 2 外壳，可生成 macOS、Windows、Android 和 iOS/iPadOS 应用。

## 当前交付内容

- 桌面主机服务，支持 macOS、Windows 和 Linux
- 局域网内低延迟画面流，二进制 JPEG 帧，旧帧会自动丢弃
- 鼠标移动、点击、滚轮、键盘按键和文本输入
- 一次性 6 位配对码，配对码在主机本地显示
- PWA 响应式界面，可安装到 iOS、iPadOS、Android、macOS 和 Windows
- Tauri 2 打包壳，桌面端可直接启动主机服务并自动填入本机连接信息，移动端作为控制器
- 统一的 KunKun Remote 应用图标，覆盖 PWA、Windows、macOS、Android 和 iOS/iPadOS
- 深色高对比界面，适合手机、平板和桌面窗口

## 快速运行

### 1. 启动主机

```bash
cd host-agent
cargo run --release -- --bind 0.0.0.0:24800
```

终端会显示类似下面的信息

```text
坤坤远程主机已启动
本机地址 http://192.168.1.20:24800
配对码 483921
```

首次运行需要授予屏幕录制权限和辅助功能权限。macOS 在“系统设置 → 隐私与安全性”中允许终端或应用访问“屏幕录制”和“辅助功能”。Windows 可能需要允许应用通过专用网络通信。

### 2. 连接设备

在同一局域网的手机、iPad、Mac 或 Windows 浏览器中打开主机地址，输入配对码即可连接。也可以把 `web` 目录用任意静态服务器托管，然后在界面中填写主机地址。

```bash
cd web
python3 -m http.server 8080
```

### 3. 生成桌面或移动应用

Tauri 2 需要 Rust、Node.js 以及目标平台 SDK。先安装依赖，再初始化平台工程

```bash
cd desktop
npm install
npm run tauri:dev

# Android
npm run tauri:android:init
npm run tauri:android:dev

# iOS / iPadOS
npm run tauri:ios:init
npm run tauri:ios:dev
```

发布构建

```bash
npm run tauri:build
npm run tauri:android:build
npm run tauri:ios:build

# arm64 Android 安装包
npm run tauri:android:build:arm64

# 无签名 iOS / iPadOS 归档
npm run tauri:ios:build:unsigned
```

`tauri:build` 会先构建 `host-agent`，再把主机程序和 `web` 资源一起放入桌面安装包。移动端使用控制器模式，主机服务需要运行在一台桌面电脑上。

推送到 GitHub 的 `main` 分支会自动触发 `.github/workflows/native-build.yml`。该工作流在 Windows runner 生成 NSIS/MSI，在 Android runner 生成 arm64 APK/AAB，在 macOS runner 生成无签名 iOS/iPadOS 归档。构建结果会保存在 GitHub Actions Artifacts 中。

### 公网连接

仓库新增 `relay-server`，用于把被控电脑主动发起的 WebSocket 连接转发到控制端。这样主机不需要公网入站端口，适合部署在自己的 VPS 上。详细步骤见 [`relay-server/README.md`](relay-server/README.md)。公网使用时建议配置长随机令牌，并通过 HTTPS/WSS 反向代理提供服务。

桌面端设置页已经提供公网中继配置。填入 VPS 地址、会话名和令牌后，点击“启动本机主机”，应用会自动启动本机 Host Agent，并把公网控制地址填入连接表单。中继地址可以填写 `http://你的VPS:24801`，如果前面配置了 Caddy，则填写 `https://你的域名`。

## 性能参数

主机服务默认 20 FPS、JPEG 质量 82，连接端只保留最新帧，避免网络抖动时堆积画面。可以通过环境变量调整

```bash
KUNKUN_FPS=30 KUNKUN_JPEG_QUALITY=88 cargo run --release -- --bind 0.0.0.0:24800
```

对于公网使用，建议将服务放在 WireGuard、Tailscale 或自建反向代理之后。当前版本的配对码用于局域网自托管，不应直接把 24800 端口暴露到公网。

## 平台说明

- macOS 和 Windows 可以运行主机服务，也可以运行 Tauri 桌面控制端。
- iPhone、iPad 和 Android 直接安装 PWA，或者使用 Tauri 移动控制端连接桌面主机。
- iOS、iPadOS 和 Android 系统不会执行屏幕采集与键鼠注入，移动端定位是远程控制器。
- 默认传输是局域网 WebSocket JPEG 帧，主机也可以主动连接自托管 relay 走公网。默认 20 FPS、质量 82，并通过丢弃旧帧控制延迟。当前尚未包含端到端加密、硬件 H.264/AV1 编码和多显示器切换。
- App Store、Google Play、Windows 和 macOS 的签名发布需要各平台开发者证书与 SDK。源码已经准备好对应的 Tauri 工程，但本仓库不包含任何账号证书或签名文件。
- 移动端配置文件会关闭桌面主机资源打包，只构建控制器，避免把 macOS 或 Windows 主机二进制错误地放进 Android/iOS 安装包。

## 工程结构

```text
host-agent/       Rust 主机服务、屏幕采集和输入注入
web/              可安装 PWA 控制端
 desktop/         Tauri 2 跨平台外壳
 docs/            协议和打包说明
```

## 许可与隐私

本工程代码采用 MIT 许可。所有画面和输入事件都在用户选择的主机与控制端之间传递，项目不包含商业中继或账号系统。使用时请只控制自己拥有或获明确授权的设备。

项目地址

<https://github.com/yujingkun1/kunkun-remote>
