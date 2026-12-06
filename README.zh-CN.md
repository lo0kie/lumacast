# LumaCast（中文对照）

LumaCast 是一个轻量的桌面 DLNA/UPnP 媒体渲染器（DMR）：手机视频 App 在同一局域网内发现它，把视频投过来，由你选择用本机播放器还是浏览器播放。提供两个版本：完整版随包提供 [mpv](https://mpv.io/)；Lite 版不包含 mpv，用户可自行安装并通过播放器插件接入。应用常驻托盘，提供设备状态、投屏选择与主题化设置页；播放本身完全交给所选播放器。

当前以 Windows 11 x64 为唯一实现目标。平台差异集中在 `src-tauri/src/platform.rs`（可执行文件探测、控制台窗口、mpv IPC 端点、系统打开、插件脚本、文件选择过滤器、网卡命名、SSDP socket、托盘点击）与前端 `src/config/desktop.ts` 的 `TITLEBAR_POLICY`；macOS / Linux 的标题栏策略与分支已预留，但内部播放器接入暂未启用，避免出现“能编译但未验证”的半成品。

## 特性

- SSDP 自动发现，支持标准 M-SEARCH、alive/byebye 广播。
- AVTransport / RenderingControl / ConnectionManager 三个 UPnP 服务，兼容常见手机投屏 App。
- 完整版内置 mpv，无需安装；Lite 版可在播放器插件中填写 mpv 可执行文件地址，并选择「mpv（内置协议）」。mpv（JSON IPC）与 VLC（HTTP 接口）支持播放、暂停、停止、进度、音量、静音和倍速；PotPlayer、MPC 与通用播放器以“仅启动”方式接入。
- 可选“通过应用转发”：由本地 HTTP 端点把当前投屏转给播放器，处理 `file://` 路径与 Range 拖动；HLS 仍直接交给播放器。
- 首次投屏或当前没有活动目标时，会弹出一个独立的 Tauri “选择播放器”窗口；选定后，同一目标内切换视频会直接沿用，不再重复询问，也不会自动拉起播放器。
- 设备描述、SCPD、SOAP、GENA `LastChange` 事件完整实现。
- 浏览器接收：局域网内打开 `/receiver` 即可用 HTML5 播放器同步接收当前投屏并控制播放，支持 HLS（`.m3u8`），进度会回传给桌面端；本地文件与远端直链都会自动经应用转流给浏览器。接收页关闭后，下一次投屏会自动重新打开它。
- 插件系统：按 `plugin.json` 订阅播放/音量/设备事件，或在 `players` 中声明播放器（自带进程，或选用内置 `mpv_ipc` / `vlc_http` / `launch` 传输驱动已安装的播放器）；独立进程执行，默认关闭。
- 「插件」页内置添加/编辑表单，可直接创建或修改插件与播放器声明，无需手写清单。
- Tauri 2 桌面壳，托盘常驻、开机自启、启动最小化。
- React 19 + TypeScript 严格模式前端，DDD 分层与 ESLint 边界约束。
- CSS 变量主题：明暗模式、五种强调色、三档密度、字号/整体缩放。
- 简体中文界面，使用 react-i18next，资源键类型化；语言支持中文与跟随系统。
- SQLite 统一存储适配器，浏览器开发时自动回退 localStorage。
- 统一前后端日志：开发保留调试细节，生产只记录生命周期、异常与必要的排障信息。

## 环境要求

- Windows 11 x64（WebView2 通常已随系统安装）
- Node.js 22+
- pnpm 10+
- Rust stable 1.85+
- Python 3.12+（仅用于 `scripts/` 下的构建与校验脚本）
- 7-Zip 或系统自带 `tar`（完整版构建时解压 mpv 压缩包）
- 完整版无需安装 mpv；Lite 版需要 mpv 时请自行安装，并在「插件」页添加播放器插件、填写可执行文件地址。也可使用 VLC 3+（完整播放控制）、PotPlayer、MPC-HC/BE 或任意可执行程序（仅启动播放）。程序可在 `PATH` 中，也可填写绝对路径

`mpv.exe` 约 117 MiB，不进入 Git；完整版首次构建会自动按固定哈希下载并解压。
需要离线构建时先执行 `python scripts/fetch_mpv.py`。

## 快速开始

```powershell
pnpm install
pnpm run verify
pnpm run tauri:dev
```

仓库自带提交前校验钩子，克隆后执行一次启用；之后每次 `git commit` 都会先运行 `scripts/verify.py`：

```powershell
git config core.hooksPath .githooks
```

首次启动会生成设备 UDN 并在 `38080` 端口启动 DLNA 服务。Windows 防火墙提示出现时，请允许专用网络；随后在手机视频 App 的“投屏/电视”列表中选择 LumaCast，并在桌面端弹出的“选择播放器”窗口里决定这次用哪个播放器。后续切换视频会沿用已选目标。

仅调试界面时可以使用浏览器模式（mock 播放器 + localStorage，不启动真实 DLNA）：

```powershell
pnpm run dev
```

## 常用命令

| 命令                               | 说明                                                |
| ---------------------------------- | --------------------------------------------------- |
| `pnpm run dev`                     | Vite 浏览器开发模式                                 |
| `pnpm run tauri:dev`               | Tauri 桌面开发模式                                  |
| `pnpm run build`                   | 构建前端到 `dist/`（静态检查交给 `check:parallel`） |
| `pnpm run tauri:build`             | 构建完整版桌面安装包                                |
| `pnpm run build:app`               | 构建完整版并复制到 `artifacts/`                     |
| `pnpm run build:app --lite`        | 构建 Lite 版并复制到 `artifacts/`                   |
| `pnpm run build:app --all`         | 依次构建两个版本                                    |
| `pnpm run verify`                  | 格式、lint、类型、测试、构建、Rust 检查             |
| `pnpm run verify:fast`             | 同上，跳过前端构建                                  |
| `pnpm run verify:rust`             | 只跑 Rust 检查                                      |
| `pnpm run check:parallel`          | 并行跑架构/格式/lint/类型/测试，失败即停            |
| `pnpm run check:architecture`      | 分层边界、命令契约、跨语言契约三项检查              |
| `pnpm run check:contracts`         | 只跑跨语言契约检查                                  |
| `pnpm run format` / `format:check` | Prettier 写入 / 检查                                |
| `pnpm run lint` / `lint:fix`       | ESLint 检查 / 修复                                  |
| `pnpm run test` / `test:watch`     | Vitest 单次 / 监听                                  |
| `pnpm run icons`                   | 由 `src/assets/brand/app-icon.svg` 派生全部尺寸图标 |

## 文档

- [架构与分层](docs/ARCHITECTURE.md)
- [扩展指南](docs/EXTENDING.md)
- [配置项与网络说明](docs/CONFIGURATION.md)
- [主题与设计变量](docs/THEMING.md)
- [插件开发与事件协议](docs/PLUGINS.md)
- [第三方组件与许可证](docs/THIRD_PARTY_NOTICES.md)
- [故障排查](docs/TROUBLESHOOTING.md)
- [常见问题](docs/FAQ.md)
- [路线图](docs/ROADMAP.md)
- [贡献指南](../CONTRIBUTING.md)
- [安全策略](../SECURITY.md)
- [行为准则](../CODE_OF_CONDUCT.md)
- [治理说明](../GOVERNANCE.md)
- [更新日志](../CHANGELOG.md)

## 许可证

[MIT](LICENSE)。随包第三方组件与许可证说明见 [docs/THIRD_PARTY_NOTICES.md](docs/THIRD_PARTY_NOTICES.md)。
