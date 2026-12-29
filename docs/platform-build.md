# 平台构建记录

坤坤远程使用同一套 Web UI 和 Tauri 2 外壳。主机端是 Rust 程序，控制端可以是浏览器 PWA 或 Tauri 应用。

## 已验证

- `host-agent` 在当前 macOS arm64 环境通过 `cargo check` 和 release build
- PWA 通过 Vite production build
- Tauri Rust 工程通过 `cargo check`
- macOS arm64 `.app` 和 `.dmg` 已生成
- 本机启动、配对码连接、JPEG 画面帧、鼠标/键盘输入通道已完成局域网回归

## 桌面构建

```bash
cd desktop
npm install
npm run tauri:build
```

`beforeBuildCommand` 会先构建 `host-agent` 和 Web 资源，Tauri 资源配置会把主机程序与 `web` 目录放进安装包。

## Android

安装 Android Studio、Android SDK、NDK、JDK，并设置 `ANDROID_HOME`。首次执行

```bash
npm run tauri:android:init
npm run tauri:android:build:arm64
```

Android 应用作为控制器连接桌面主机。不要在移动端尝试运行屏幕采集主机。

## iOS 和 iPadOS

需要完整 Xcode、Xcode Command Line Tools、Apple Team ID 和 iOS Rust target。首次执行

```bash
npm run tauri:ios:init
npm run tauri:ios:build:unsigned
```

同一个 iOS 工程可以在 Xcode 中选择 iPhone 或 iPad 目标。真机安装需要 Apple 开发者签名。

## GitHub Actions

`.github/workflows/native-build.yml` 已经配置了三个原生构建任务。

- Windows runner 生成 NSIS 和 MSI
- Ubuntu runner 生成 Android arm64 APK 和 AAB
- macOS runner 生成无签名 iOS/iPadOS device 和 simulator 构建结果

GitHub Actions 的 iOS 结果是无签名产物，不能直接安装到普通 iPhone 或 iPad。安装真机版本前需要在 Xcode 中选择自己的 Team 并完成签名。Android APK 可以直接用于测试，AAB 用于后续 Google Play 发布。

## 当前传输实现

主机以 WebSocket 推送 JPEG 帧，控制端回传 JSON 输入事件。默认 20 FPS、JPEG 质量 82，并且只保留最新帧来降低排队延迟。公网使用可以部署仓库内的 `relay-server`，主机主动连出后由 relay 转发，配对码不承担公网身份认证职责。正式环境请使用 HTTPS/WSS 和长随机令牌。
