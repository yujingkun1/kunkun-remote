# Tauri 2 外壳

`desktop` 目录提供同一套界面在 macOS、Windows、Android、iOS 和 iPadOS 上的打包入口。移动端默认作为控制器使用，桌面端可以通过 Rust 命令启动随包提供的主机服务。

构建前先编译主机服务

```bash
cd ../host-agent
cargo build --release
```

然后回到本目录执行 `npm install` 和平台命令。iOS/iPadOS 需要完整 Xcode，Android 需要 Android Studio 与 SDK。
