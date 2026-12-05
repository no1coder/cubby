# Cubby for Windows

Windows 原生适配版本，基于 [no1coder/cubby](https://github.com/no1coder/cubby) 的设计规范与核心逻辑构建。

## 为什么无法直接编译原仓库

原仓库（`Package.swift`、`Sources/CubbyCore`、`Sources/Cubby`）是纯 macOS 14+ 原生 Swift 6 应用（约 600 个 Swift 文件、6.5 万行代码），深度依赖以下 Apple 平台专有框架，无法在 Windows 上直接编译：

- UI 层：`AppKit`（`NSPanel`、`NSStatusItem`、`NSPasteboard`、`NSVisualEffectView`）、`SwiftUI`
- 截屏与 OCR：`ScreenCaptureKit`、`CoreGraphics`、`Vision`
- 热键与输入：`Carbon`、`CGEventTap`、`ApplicationServices`
- 加密与翻译：`Security`（macOS Keychain）、`CryptoKit`、`Translation`（macOS 26）、`NaturalLanguage`

## Windows 版本架构（`windows/`）

`windows/` 目录新增了完整的 Windows 原生实现，采用 **Rust + Win32 API + Tauri v2 (WebView2) + React/TypeScript**：

| 模块 | macOS 原版实现 | Windows 适配实现 |
| --- | --- | --- |
| 剪贴板监听与读写 | `NSPasteboard` | Win32 `GetClipboardSequenceNumber` / `OpenClipboard` / `CF_UNICODETEXT` / `RTF` / `HTML` / `CF_DIB` / `PNG` / `CF_HDROP`，遵守 Windows 密码管理器隐私标记 |
| 直接粘贴到上一应用 | `NSWorkspace` + `CGEvent` (`⌘V`) | Win32 `GetForegroundWindow` + `SetForegroundWindow` + `SendInput` (`Ctrl+V`) |
| 加密保险库 & 密钥保护 | `CryptoKit` + macOS Keychain | `AES-256-GCM` 加密存储于 `%APPDATA%\Cubby\Vault`，主密钥与 LLM API Key 使用 **Windows DPAPI** (`CryptProtectData`) 保护 |
| 地址守护（防劫持） | `CubbyCore/Security` | 完整移植 ETH（EIP-55 Keccak-256）、BTC/LTC（Bech32 + Base58Check）、TRON、Solana、银行卡（Luhn）校验与篡改警示窗口 |
| 全局热键 & 托盘 | `Carbon` + `NSStatusItem` | `tauri-plugin-global-shortcut` + Windows 系统托盘菜单 |
| 面板与五种布局 | `NSPanel` + `SwiftUI` | 鼠标旁 / 托盘附近 / 屏幕中央 / 固定右侧 / 固定底部 + 只看图片两列网格 + 浅色/深色/跟随系统 |
| 拆词（Text Pick） | `NLTokenizer` + `NSDataDetector` | Rust 实体保护（URL/邮箱/电话）+ 中英文词块拆分与拖拽选取 |
| 晾衣绳（Clothesline） | 顶部透明 `NSPanel` | 顶部透明置顶窗口 + 下垂绳索与木夹子，最多 12 张图 |
| 截图与标注 | `ScreenCaptureKit` + CoreGraphics | Win32 GDI `BitBlt` + `DWMWA_TRANSITIONS_FORCEDISABLED` 零动画秒切 + 自动识别窗口悬停高亮 + 8 手柄微调 + 15×15 像素放大镜取色 (`C`) + 矩形/椭圆/箭头/画笔/荧光笔/马赛克/文字/序号 + 贴到屏幕 + 保存 PNG |
| 截图 OCR 与原位翻译 | Apple Vision + macOS 26 Translation | Windows 原生离线 WinRT `OcrEngine`（像素坐标 + 前/背景色采样）+ 批量大模型原位排版译文 + 卷帘对比 + 按住空格看原文 + 悬停看原文 |
| AI 翻译 | macOS 26 Translation + OpenAI 兼容 LLM | 兼容 OpenAI Chat Completions 接口（DeepSeek / 通义千问 / Kimi / 智谱 GLM / OpenAI / OpenRouter / 本机 Ollama / 自定义），支持自动拉取 `/models` 可用模型列表与连接测试 |
| 开机自启 | `ServiceManagement` | Windows 注册表 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` |

## 常用快捷键（Windows）

- `Ctrl+Shift+V`：打开 / 关闭主面板（全局，可修改）
- `Ctrl+Alt+V`：打开只看图片网格（全局）
- `Alt+Shift+2`：截图与标注（悬停单击选窗口 / 拖拽框选 / 双击完成 / `Ctrl+T` 提取文字 / `Ctrl+Shift+T` 原位翻译）
- `Ctrl+Alt+T`：显示 / 收起晾衣绳（全局）
- `Enter` / `Shift+Enter` / `Ctrl+Enter`：粘贴 / 切换纯文本粘贴 / 仅复制
- `Ctrl+1` – `Ctrl+9`：快速粘贴前 9 条（自动跳过被篡改地址）
- `Space` / `Ctrl+Y`：侧边预览
- `Ctrl+B`：拆词选取
- `Ctrl+T`：AI 翻译卡
- `Ctrl+P` / `Ctrl+L` / `Ctrl+Shift+P`：收藏 / 挂晾衣绳 / 贴到屏幕
- `Ctrl+Backspace` / `Ctrl+Z`：删除 / 撤销删除
- `Esc`：逐级返回关闭

## 从源码构建（Windows）

前置条件：Node.js 20+、Rust (`x86_64-pc-windows-msvc`)、Visual Studio Build Tools (MSVC)、WebView2 Runtime（Windows 10/11 已内置）。

```powershell
cd windows
npm install
npm run build
# 在 Visual Studio Developer Command Prompt (x64) 中执行：
cargo build --release --manifest-path src-tauri/Cargo.toml
```

编译产物位于 `windows/src-tauri/target/release/cubby.exe`（便携单文件绿色版，双击即可运行）。
