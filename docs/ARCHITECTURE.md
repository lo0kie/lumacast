# 架构

LumaCast 是一个基于 Tauri 2 的桌面 DLNA/UPnP MediaRenderer（DMR）。Rust 进程负责 SSDP 发现、HTTP/SOAP/GENA 设备协议、设备状态与播放器控制；WebView 前端只通过能力端口调用命令，不直接接触网络、文件系统或播放器进程。

## 技术栈

| 层       | 技术                                                                          | 版本                          |
| -------- | ----------------------------------------------------------------------------- | ----------------------------- |
| 桌面壳   | Tauri                                                                         | 2.13                          |
| 后端     | Rust                                                                          | 1.85+（edition 2021）         |
| 前端框架 | React                                                                         | 19.3                          |
| 语言     | TypeScript                                                                    | 5.9                           |
| 构建     | Vite                                                                          | 8.4（Rolldown/Oxc）           |
| 样式     | Tailwind CSS                                                                  | 4.3                           |
| 无头组件 | Radix UI Primitives（Select、Slider、Switch、Tooltip、RadioGroup、Accordion） | 当前锁定版本见 `package.json` |
| 图标     | lucide-react（界面）+ `src/assets/brand/app-icon.svg`（品牌/应用图标）        | 1.87                          |
| 路由     | react-router-dom                                                              | 7.18（HashRouter）            |
| 国际化   | react-i18next + i18next                                                       | 当前锁定版本见 `package.json` |
| 存储     | SQLite（`tauri-plugin-sql`），浏览器开发时回退 localStorage                   | 2.x                           |

所有依赖在 `package.json` / `Cargo.toml` 中锁定；升级时同时更新锁文件并运行 `pnpm run verify`。

品牌与应用图标只有一个矢量源：`src/assets/brand/app-icon.svg`。`pnpm run icons` 调用
`tauri icon` 从该文件派生 Windows、macOS、iOS、Android 所需的全部尺寸；标题栏与浏览器
接收页通过 `BrandMark` / 同一 SVG 导入复用这份主图，不维护第二套手写图标或 PNG 源。

## 目录结构

```text
lumacast/
├─ src/                          前端
│  ├─ contracts/                 跨进程/HTTP 的稳定类型词汇
│  ├─ composition/               组合根：唯一绑定 application 与 infrastructure 的地方
│  ├─ domain/                    实体、值对象、默认值、校验；无外部依赖
│  │  ├─ models.ts               领域模型与共享传输类型
│  │  ├─ constants.ts            设备边界与默认值
│  │  ├─ theme.ts                主题模型默认值与范围
│  │  ├─ defaults.ts
│  │  └─ validation.ts
│  ├─ application/               用例、服务、端口、状态桥
│  │  ├─ ports/                  Status / Settings / Playback / Cast / Plugin / Storage
│  │  ├─ useCases/               bootstrap / preferences
│  │  ├─ services/               SettingsService / StatusService / TransportService
│  │  └─ store/                  zustand store 工厂 + Provider / 选择器 Hook
│  ├─ infrastructure/            适配器实现
│  │  ├─ ipc/                    Tauri invoke/event，mock 客户端
│  │  └─ storage/                SQLite / localStorage
│  ├─ interfaces/                页面、组件、布局、路由、Provider、Hook
│  ├─ config/                    APP、断点、主题呈现、桌面平台策略、运行时探测、导航常量
│  ├─ shared/                    跨层纯工具：日志门面、全局异常捕获
│  ├─ i18n/                      react-i18next 资源、语言注册表、类型化 t()
│  ├─ styles/                    SCSS：CSS 变量、Tailwind 映射、工具类
│  ├─ receiver/                  浏览器接收页源码：入口 + 端口实现
│  └─ test/                      Vitest + Testing Library
├─ src-tauri/src/                Rust
│  ├─ domain/                    设备/会话/设置/事件，无外部依赖
│  ├─ application/               Runtime 门面 + configure/playback/device；DTO、Ports
│  ├─ infrastructure/
│  │  ├─ dlna/                   SSDP、description、SCPD、SOAP、GENA、HTTP
│  │  ├─ player/                 mpv JSON IPC、VLC HTTP、仅启动适配器、MockPlayer
│  │  ├─ plugins/                外部插件发现、执行、事件桥
│  │  ├─ storage/                settings.json、UDN
│  │  ├─ net.rs                  网卡/地址选择
│  │  └─ events.rs               Tauri 事件适配器（无状态）
│  ├─ interfaces/                Tauri commands、托盘、picker 窗口与 presenter
│  ├─ state.rs                   组合根、后台监控任务
│  ├─ platform.rs                平台差异：可执行探测、控制台、IPC、系统打开、插件脚本、网卡/SSDP、托盘
│  ├─ logging.rs                 日志初始化：开发 stderr、生产滚动文件、panic 捕获
│  ├─ config.rs                  全局常量
│  └─ lib.rs                     Tauri 插件、数据库建表、窗口生命周期
├─ examples/plugins/             可复制的示例插件
├─ scripts/                      Python 3.13 标准库脚本
├─ docs/                         架构、配置、主题、插件文档
└─ .github/workflows/ci.yml      CI
```

## 依赖方向

前端与后端都遵守同一规则；`contracts` 是最内层的共享词汇：

```text
interfaces ─┐
            ├─→ application ─→ domain ─→ contracts
infrastructure ─┘
```

- `contracts` 不引用任何应用模块。
- `domain` 只依赖 `contracts`，不引用 UI 配置、i18n、存储或框架。
- `application` 只引用 `domain`，通过端口接口描述外部能力。
- `infrastructure` 实现 `application` 的端口。全局快捷键由 `GlobalShortcut` 端口描述，Tauri 适配器负责平台注册与回滚；设置页录制期间通过命令临时挂起。
- `interfaces` 只调用 `application`，不直接引用 `infrastructure`。
- `composition`（前端组合根）是唯一同时依赖 `application` 与 `infrastructure` 的地方，供入口装配使用。
- `shared` 只放无业务状态、无框架依赖的纯工具；任何前端层都可以引用，但 `shared` 不反向依赖业务层。
- `receiver`（浏览器接收页）只依赖 `@/contracts` 与本地模块，通过 HTTP `/api` 与桌面端通信。

分层由 `scripts/check-boundaries.mjs` 统一强制，同时扫描前端 `import` 与 Rust `use`，并跳过 `#[cfg(test)]` 中的替身引用；`scripts/check-commands.mjs` 另外校验 37 个 Tauri 命令与前端 `invoke` 调用的参数契约，`scripts/check-contracts.mjs` 则比对 `src/contracts` 与 Rust 侧的常量、枚举、事件名与版本是否一致。三者由 `pnpm check:architecture` 统一执行，并作为 `pnpm check:parallel` 与 `scripts/verify.py` 的一部分运行；`pnpm build` 只做打包，不重复跑检查。新增跨层调用时先加端口，不要在页面里直接 `invoke` 或读数据库。

## 日志策略

日志按运行环境分层，目标是开发时能定位问题，生产时只留下可支持故障排查的必要信息。

| 范围          | 开发构建                 | 生产构建                                                    |
| ------------- | ------------------------ | ----------------------------------------------------------- |
| 前端 / 接收页 | DevTools，`debug` 及以上 | 仅 `warn` / `error`                                         |
| Rust          | stderr，`debug` 及以上   | `%LOCALAPPDATA%\LumaCast\logs\` 每日滚动文件，`info` 及以上 |

- 前端统一使用 `src/shared/logger.ts` 的 `createLogger(scope)`，禁止页面直接调用 `console.*`；`installGlobalErrorLogging()` 捕获未处理异常与 Promise 拒绝。
- Rust 统一使用 `tracing`；`logging.rs` 负责初始化与 panic hook，日志只输出生命周期、设置应用、设备启停、播放器可用性、插件数量、投屏目标和异常，不记录逐秒进度、逐条 SOAP/GENA 或高频轮询。
- URI、文件路径、播放器命令与页面级细节只放在 `debug`，生产默认过滤；`RUST_LOG` 可临时覆盖 Rust 默认过滤级别。

## 关键模块

### Rust

- **`application::Runtime`**：唯一的可变状态中心。`RwLock<Settings>`、`RwLock<MediaSession>`、音量/静音原子量、`RwLock<Arc<dyn MediaPlayer>>`、`RwLock<DeviceRuntime>`。所有修改都会经过 `EventSink::emit_status` 把完整 `AppStatus` 推给前端。`set_media` 在没有活动目标时把投屏排入待选队列（`MediaSession.target = None`）；已有目标时沿用该目标，内部播放器会直接加载新媒体，浏览器接收页则收到新的播放会话。`select_cast(adapterId)` 按目录里的适配器创建播放器并加载媒体，选择浏览器接收时由接收页回报进度，`refresh_from_player` 也不会覆盖非内置目标的会话。播放器目录不来自设置：完整版内置 `builtin:mpv` 与 `builtin:browser`，Lite 版只有 `builtin:browser`；外部插件在 `plugin.json` 的 `players` 数组中贡献自己的播放器（`plugin:<pluginId>:<playerId>`），合并后最多 8 项、内置在前。插件与播放器适配器是两层：插件负责清单、目录与启用状态，适配器只是投屏目标；内置播放器没有插件外壳。版本差异由 `build.rs` 的 `lumacast_lite` cfg 决定，资源与安装标识由 Tauri 配置切换。
- **`application::ports`**：`MediaPlayer`（load/play/pause/stop/seek/volume/mute/speed/snapshot/available）、`MediaPlayerFactory`（按播放器类型选择适配器）、`MediaRelay`（受令牌保护的本地转流）、`EventSink`、`SettingsStore`、`Autostart`、`DeviceHost`、`PluginCatalog`（插件生命周期）、`PluginFiles`（插件目录里的文本文件）、`PlayerSettings`（内置播放器开关）、`ExternalLauncher`、`ReceiverAssets`。
- **`infrastructure::dlna::service::DlnaService`**：启动/停止/重启设备。HTTP 监听默认 38080，被占用时自动回退到随机端口；SSDP 失败只降级发现能力，不影响 HTTP 控制。
- **`infrastructure::dlna::ssdp`**：绑定 `0.0.0.0:1900`，加入 `239.255.255.250`；为每块局域网网卡各建一个发送 socket 并用 `IP_MULTICAST_IF` 钉住组播出口。响应 M-SEARCH（按来源子网选网卡单播回复），周期发送 alive（启动时连发 3 轮），停止时发送 byebye。`BOOTID.UPNP.ORG` 每次启动递增，让控制端丢弃旧缓存。
- **`infrastructure::dlna::http`**：axum 路由：
  - `GET /description.xml`
  - `GET /scpd/{AVTransport,RenderingControl,ConnectionManager}.xml`
  - `POST /control/{service}`
  - `SUBSCRIBE` / `UNSUBSCRIBE /event/{service}`
  - `GET /receiver`、`/receiver.html`、`/receiver.js`、`/receiver-hls.js`：浏览器接收页资产（来自 `dist/receiver/` 与 `public/`）
  - `GET /api/status`、`POST /api/transport`：浏览器接收页的同步与控制接口
  - `POST /api/progress`：浏览器接收页回报实际播放进度（仅浏览器目标生效）
  - `GET /receiver/media`：把当前会话媒体（本地文件或远端直链）转流给浏览器，支持 Range
  - `GET /player/stream/{token}`：把当前会话的本地文件或 HTTP(S) 单文件转给启用“通过应用转发”的播放器，支持 Range；令牌每次启动随机生成，HLS 不经过此端点
- **`infrastructure::dlna::soap`**：解析 `SOAPACTION` 与 XML 参数，调用 `Runtime`；返回 SOAP 响应或 UPnP fault。实现 AVTransport、RenderingControl、ConnectionManager 的核心动作。
- **`infrastructure::dlna::gena`**：按 SID 保存订阅者，每秒推送 `LastChange`，失败或过期自动清理。
- **`infrastructure::player`**：`MpvPlayer` 使用 JSON IPC。完整版解析随包 `mpv/mpv.exe` 并使用无边框、无任务栏窗口；Lite 版与插件声明的 `mpv_ipc` 使用用户安装的 mpv，保留其原生窗口。`VlcPlayer` 启动 VLC 的本机 HTTP 接口并轮询 `status.json`；`LaunchPlayer` 面向 PotPlayer/MPC/通用程序，只负责启动与停止，没有控制通道时进度固定为 `0`，不按墙上时间估算。
- **`platform`**：唯一的平台差异层。集中处理可执行文件探测（Windows `where.exe` / Unix `command -v`）、隐藏控制台窗口、mpv IPC 端点（命名管道 / Unix socket）、系统默认程序打开、插件入口解释器、播放器文件选择过滤器、网卡命名偏好、SSDP socket 选项与托盘左键行为，以及“当前平台是否实现内部播放器”、Windows 系统强调色读取（`DWM\AccentColor`）。当前仅 Windows 返回支持；其他平台仍有浏览器接收，播放器请求会明确返回 `unsupported_platform`。添加新平台时只改这一层和前端 `src/config/desktop.ts`。
- **`infrastructure::player::mpv`**：Windows 命名管道 `\\.\pipe\lumacast-<实例唯一 ID>`（Unix 为 socket），按 `request_id` 匹配 JSON 响应；首次命令时以 `--idle=yes --keep-open=yes` 启动所选播放器条目的 mpv。
- **`interfaces::presentation::PickerPresenter`**：订阅 `lumacast://cast-prompt` 事件，维护自己的 pending 去重状态，并创建/显示/销毁独立的 `picker` 窗口（`index.html#/picker`）；应用层只发布“有待选投屏”，不决定窗口生命周期。关闭该窗口由前端转成「忽略本次投屏」。
- **`infrastructure::plugins::PluginManager`**：扫描 `app_config_dir()/plugins/*/plugin.json`，校验 id、事件、入口路径与 API 版本，保存启用状态到 `plugins.json`。事件触发时以独立进程运行已启用的插件，stdin 写入 JSON，按 `timeoutMs` 超时；同一插件的事件按 FIFO 串行执行，每插件最多排队 32 条，全局并发上限 8。首次启用前需要记录信任；信任同时记录清单与入口脚本的 SHA-256，文件变化、重新扫描或手动撤销都会让插件回到未信任并停用。stdout/stderr 末尾与最近一次运行结果保存在内存中供界面展示。
- **`infrastructure::plugins::PluginEventSink`**：`EventSink` 装饰器。把高频的会话刷新收敛成 `playback.started/paused/resumed/stopped`、`volume.changed`、`device.started/stopped`，再转交 `PluginManager`；状态事件仍原样转发给 Tauri。
- **`state.rs`**：组合根。加载/创建设备 UDN，从 `JsonSettingsStore` 读取设备设置，构造 PluginManager、PluginEventSink、Runtime、DlnaService、`ConfigureDevice`，启动 750ms 监控循环刷新播放进度。主窗口以 `visible: false` 创建：前端完成 bootstrap、应用主题并画出首帧后调用 `frontend_ready`，Rust 才显示窗口（`startMinimized` 为真时不显示）；Rust 另有 3 秒兜底定时器，前端脚本加载失败时照常显示。窗口位置与大小不做持久化。
- **`application::configure::ConfigureDevice`**：归一化并持久化设备设置、同步 `Autostart` 端口、在端口变化时通过 `DeviceHost` 重启 DLNA。命令层只做参数翻译。
- **`application::{playback, device}`**：`Playback` 独占会话、播放器进程和 cast 选择；音量/静音和进度对内部播放器只保留“最近一次快照”，命令成功后从 `snapshot()` 回读，不采用请求值或乐观更新；浏览器目标的进度与音量由接收页回报。`DeviceState` 独占网络与播放器健康状态。播放器身份是稳定的适配器 id（`plugin:<pluginId>:<playerId>`）；插件重载后目录整体替换，活动目标按 id 重新解析。
- **`interfaces::commands`**：`get_status`、`frontend_ready`、`system_accent_color`、`configure_device`、`transport`、`select_cast`（可带 `adapterId`）、`dismiss_cast`、`open_cast_picker`、`close_cast_picker_window`，以及插件命令（列表/重载/开关/目录/协议）。命令错误统一为 `{ code, message }`。选择浏览器接收时由 Rust 打开接收页，避免选择器窗口销毁后前端来不及打开。

### 前端

- **`domain`**：`DeviceSettings`（Rust 拥有）、`Preferences`（界面拥有）、`PlayerAdapter`（插件声明的播放器，`source` 区分内置/外部）、`DeviceStatus`、`MediaSession`、`AppStatus`；`normalizeDeviceSettings` / `normalizePreferences` 只做当前模型的不变量归一化。`domain` 自带设备边界与主题模型，不反向依赖 UI 配置。
- **`application`**：按能力拆分为 `StatusPort`、`SettingsPort`、`PlaybackPort`、`CastPort`、`PluginPort`，由 `AppIpcPort` 组合；服务只依赖自己需要的最小端口。`bootstrapApp` 只加载当前状态与偏好，`SettingsService` 只下发设备设置，`PluginService` 负责插件列表/开关/目录；应用状态与插件状态分别由 zustand store（`createAppStore` / `createPluginStore`）管理，Provider 只负责创建实例并在挂载时启动订阅；页面通过 `useAppStore` / `usePluginStore` 按字段订阅，多字段组合经 `useShallow` 浅比较，避免无关状态更新触发重渲染。概览页只显示播放状态，不提供播放控制或进度条，控制权属于播放器本身。
- **`infrastructure`**：`tauriClient` 实现真实 invoke/listen；`mockClient` 在浏览器开发时提供可交互的演示设备与示例插件；存储按运行环境选择 SQLite 或 localStorage。
- **`interfaces`**：HashRouter（`/picker`、`/`、`/plugins`、`/settings`、`/help`、`/about`），主页面由 `mainPages.tsx` 注册；`KeepAlivePages` 用 React 19 的 `Activity` 按路由切换 `visible/hidden`，页面状态由框架保留，切换路由不会销毁表单草稿、展开项与页面内部状态。宽屏桌面侧边栏（标题栏按钮收起、拖拽调宽、最大 20rem）+ 紧凑桌面强制图标栏 + 移动底部导航；紧凑宽度下标题栏展开按钮和拖拽手柄都禁用。主题 Provider 把设置写成 CSS 变量，`LanguageProvider` 把偏好语言同步给 `react-i18next`。标题栏从 `src/config/desktop.ts` 的 `TITLEBAR_POLICY` 读取自定义窗口按钮、双击最大化与原生按钮预留空间，不在组件里判断具体系统。`/picker` 是独立的 `picker` 窗口页面：会话处于待选状态（有 URI、无 target）时由 Rust 打开，列出已启用插件声明的全部播放器 + 忽略本次投屏；它不渲染主窗口外壳和标题栏，固定为 9:16、不可调整大小，窗口不显示在任务栏中，关闭窗口或失去焦点等同于忽略。

### 浏览器接收页

接收页是独立的 Web 页面，但**与主应用共用同一套 Vite 管线**，不写任何自定义构建脚本。

| 位置                        | 职责                                                           |
| --------------------------- | -------------------------------------------------------------- |
| `receiver.html`             | 页面骨架与内联基础样式，只有一个全屏 `<video controls>`        |
| `src/receiver/main.ts`      | 装配入口：查询 DOM、轮询、把下面各层接起来                     |
| `src/contracts/receiver.ts` | 与 Rust `ReceiverStatus` / `ProgressReport` 对应的唯一 TS 契约 |
| `src/receiver/api.ts`       | `ReceiverApi` 端口 + 同源 HTTP 实现，端点集中声明              |
| `src/receiver/hls.ts`       | `HlsController` 端口 + hls.js 实现，无 MSE 时退回原生 HLS      |
| `src/receiver/playback.ts`  | 唯一双向同步层：播放器事件 → 上报，会话状态 → 播放器           |
| `dist/receiver/`            | 构建产物：`receiver.html` / `receiver.js`                      |

**构建**：`vite build --config configs/receiver.config.ts`（别名 `pnpm build:receiver`）。
产物文件名固定、**不压缩、不混淆**，便于排查；`pnpm build` 会先构建桌面壳再构建接收页。

**资产归属**：Web 产物在 `dist/receiver/`，第三方 `public/receiver-hls.js` 在 `public/`。
Rust 不持有任何 Web 文件，只通过 `application::assets::ReceiverAssets` 端口读取产物并对外提供；
测试替身或开发服务器可实现同一端口，无需改协议代码。

**分层约束**：接收页只能依赖 `@/application/ports`（复用 `TransportCommand`）与本地模块，
禁止引用 `@/infrastructure`、`@/interfaces`，由 ESLint 的 `no-restricted-imports` 强制执行。

**单一真相源**：播放与音量只有一条同步路径——`playback.ts` 先本地乐观更新再上报，
并短暂抑制回声事件；不存在与原生控件并行的第二套控制逻辑。

## 数据流

```text
手机 App
  │ SSDP M-SEARCH
  ▼
ssdp.rs ── LOCATION ──→ GET /description.xml
  │                         │
  │                    SOAP /control/AVTransport
  │                         ▼
  │                  soap.rs → Runtime::set_media / transport
  │                         │
  │                         ▼
  │                  MediaPlayer (mpv / VLC / 启动器)
  │                         │
  │                  snapshot 每 750ms
  │                         ▼
  │                  Runtime::refresh_from_player
  │                         │
  ▼                         ▼
GENA LastChange ←──── EventSink / Tauri event lumacast://status
                            │
                            ├──→ PluginEventSink → 外部插件进程（stdin JSON）
                            ▼
                     React AppStore → 页面
```

## 存储

- 设备设置：`app_config_dir()/settings.json`，由 Rust 的 `JsonSettingsStore` 独占读写；启动时在 DLNA 之前加载。
- 外观偏好：前端 `lumacast.preferences.v1`；Tauri 环境写入 SQLite `sqlite:lumacast.db` 的 `kv(key, value, updated_at)`，浏览器开发写入 `localStorage`。
- UDN：`app_config_dir()/udn.txt`，首次启动生成并长期复用，保证设备身份稳定。
- 插件：清单位于 `app_config_dir()/plugins/<id>/plugin.json`；启用状态位于 `app_config_dir()/plugins.json`，由 Rust 插件管理器独占读写。

前端业务层只依赖 `StoragePort`，且只用于外观偏好；页面和领域模型不直接访问 SQLite 或 localStorage。

## 构建产物

| 产物                        | 路径                                 |
| --------------------------- | ------------------------------------ |
| 前端静态资源                | `dist/`                              |
| Tauri 安装包（NSIS/MSI 等） | `src-tauri/target/release/bundle/`   |
| 归档后的安装包              | `artifacts/full/`、`artifacts/lite/` |
| 完整版构建输入              | `.cache/mpv/`（按固定哈希下载）      |

## 质量门禁

`python scripts/verify.py` 依次执行：Prettier 检查、ESLint、`tsc --noEmit`、Vitest、Vite build、`cargo fmt --check`、`cargo clippy -- -D warnings`、`cargo test`。CI 在 push/PR 到 `main` 以及 `v*` tag 时运行同一组检查，并在 Windows 上产出安装包。

如需本地 Git 钩子，执行一次 `git config core.hooksPath .githooks`；`.githooks/pre-commit` 会调用完整的 `verify.py`。
