# 坤坤远程局域网协议

## WebSocket

连接地址

```text
ws://主机地址:24800/ws?code=六位配对码
```

握手成功后主机向控制端发送二进制 JPEG 帧。控制端向主机发送 UTF-8 JSON 输入事件。

## 输入事件

```json
{"kind":"move","x":0.42,"y":0.31}
{"kind":"button","button":"left","pressed":true}
{"kind":"button","button":"left","pressed":false}
{"kind":"scroll","dx":0,"dy":-4}
{"kind":"key","key":"Enter","pressed":true}
{"kind":"key","key":"Enter","pressed":false}
{"kind":"text","text":"hello"}
```

坐标使用 0 到 1 的归一化值，主机按主显示器的像素尺寸转换。输入注入需要用户在操作系统中授予辅助功能权限。
