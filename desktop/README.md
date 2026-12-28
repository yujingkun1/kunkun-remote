# Tauri 2 外壳

`desktop` 目录提供同一套界面在 macOS、Windows、Android、iOS 和 iPadOS 上的打包入口。移动端默认作为控制器使用，桌面端可以通过 Rust 命令启动随包提供的主机服务。图标资源已经生成在 `src-tauri/icons`，同时覆盖桌面、iOS/iPadOS 和 Android。

桌面构建会自动编译主机服务，也可以单独执行

```bash
cd desktop
npm install
npm run build:host
npm run build:web
```

然后执行对应的平台命令

```bash
npm run tauri:build
npm run tauri:android:init
npm run tauri:android:build
npm run tauri:ios:init
npm run tauri:ios:build
```

iOS/iPadOS 需要完整 Xcode、Apple 开发者证书和 Rust iOS target。Android 需要 Android Studio、SDK、NDK 和 JDK。移动端只提供控制器，屏幕采集和输入注入由桌面主机完成。
