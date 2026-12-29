# KunKun Remote 公网中继

`relay-server` 是一个轻量 WebSocket 中继。被控电脑主动连接 VPS 的 `/relay-host/<session>`，控制端连接 `/relay/<session>`，因此被控电脑不需要公网入站端口，也不要求家用路由器做端口转发。

## 启动 VPS 服务

```bash
cargo run --release -- --bind 0.0.0.0:24801 --token '换成一串长随机字符串' --web-root ../web
```

生产环境建议用 systemd 或 Docker 守护进程，并在防火墙只开放中继端口。当前示例使用 `ws://`，正式公网使用建议放在 HTTPS/WSS 反向代理后面。

## 启动主机端

在被控电脑上运行

```bash
./kunkun-remote-host \
  --bind 0.0.0.0:24800 \
  --code 483921 \
  --relay 'ws://你的VPS地址:24801/relay-host/home-mac?token=换成一串长随机字符串'
```

控制端在“主机地址”中填入

```text
http://你的VPS地址:24801/relay/home-mac
```

再填入同一个 6 位配对码即可。Relay 会把控制端的 WebSocket 输入和主机端的画面帧双向转发。

## 安全说明

- `--token` 是 VPS 级别的共享令牌，不能提交到公开仓库。
- 6 位配对码仍然用于单台主机的连接授权。
- 公网版本会转发桌面画面和输入事件，建议使用 HTTPS/WSS、长随机令牌，并限制 VPS 防火墙端口。
- 当前 relay 只做转发，不保存画面，也不提供账号系统、录制或端到端加密。
