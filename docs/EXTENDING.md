# 扩展指南

项目当前处于首次发布前。架构规则以“当前模型唯一真相源”为准：不为未发布的旧结构写迁移分支，也不在业务层堆叠兼容判断。

## 分层规则

```text
contracts ─→ domain ←─ application ←─ infrastructure
                         ↑
                    interfaces
```

- `contracts`：跨进程/HTTP 的稳定类型词汇，不依赖 DOM、Tauri 或 React。
- `domain`：模型、默认值、不变量；不依赖 UI 配置、Tauri、网络或存储实现。
- `application`：用例、服务、能力端口；只依赖 `contracts` 与 `domain`。
- `infrastructure`：端口实现；可以依赖应用层，但不能把 SDK 类型泄漏回应用层。
- `interfaces`：页面、组件、窗口与交互装配；只通过应用端口访问外部能力。

前端和服务端各自维护同一套边界；跨层调用必须新增端口，而不是在页面里直接 `invoke`、读数据库或访问文件系统。

## 扩展点

### 新增 IPC 能力

1. 在 `src/application/ports/index.ts` 新增最小能力接口。
2. 在 `AppIpcPort` 中组合该接口。
3. 在 `tauriClient.ts` 与 `mockClient.ts` 同时实现。
4. 需要业务编排时加到 `application/services/`，页面只消费 store/service。

### 新增播放器后端

1. 在 `src-tauri/src/application/ports.rs` 实现 `MediaPlayer`。
2. 在 `DefaultPlayerFactory`（`infrastructure/player/mod.rs`）为新的 `PlayerTransport` 分支创建适配器，把可执行文件/协议参数封装在适配器内；随包二进制放入 `src-tauri/resources/`，只在完整版的 `tauri.full.conf.json` 中注册。
3. 在 `domain/player.rs` 的 `builtin_adapters()` 中声明随应用提供的播放器适配器（`PlayerSource::Builtin`）；仅完整版提供的适配器用 `#[cfg(not(lumacast_lite))]` 包裹。外部播放器由插件清单的 `players` 数组声明，不需要改代码。
4. 若需要新的传输能力，先扩展 `PlayerTransport` 领域模型，再同步前端 `PLAYER_TRANSPORTS` 与契约。

### 新增桌面平台

1. 在 `src-tauri/src/platform.rs` 打开该平台的能力：`supports_internal_players`、`resolve_executable`、`player_ipc_endpoint`、`open_external`、`plugin_command`、`interface_name_score`、`prepare_ssdp_socket`、`tray_menu_on_left_click`。
2. 在 `src/config/desktop.ts` 补该平台各播放器的默认路径（当前没有集中路径表，路径由用户在设置页或插件清单中提供）。
3. 切换前端 `ACTIVE_PLAYER_PLATFORM`，并按 `TITLEBAR_POLICY` 检查窗口按钮、拖拽区域和原生按钮预留空间。
4. 加平台专用 Tauri 配置：macOS 使用原生 traffic lights（`decorations: true`），Linux 使用自定义标题栏；同时更新图标与打包目标。
5. 在 CI 增加对应 runner，验证 `cargo test`、`tauri build` 和安装包产物。
6. macOS 的 `.app` 需要 `open -a` 启动，且无法从 `open` 子进程拿到播放器句柄；必须补齐启动与停止语义并做真机验证。
7. 不在适配器、页面或插件管理器里直接写 `cfg!(windows)` 或系统名判断。

### 新增设备协议或投屏发现方式

实现 `DeviceHost`，把启动、重启、运行状态和地址发布封装在适配器内；`ConfigureDevice` 不依赖 DLNA。需要新的 SOAP/HTTP 能力时新增入站适配器，不要修改 Tauri command 或页面。

### 新增播放器

播放器由插件声明，不需要改应用代码：

- 内置播放器：在 `src-tauri/src/domain/player.rs` 的 `builtin_adapters()` 中追加一个 `PlayerAdapter`，复用 `PlayerTransport` 已有分支。它会出现在「插件」页的「内置播放器」区域，可单独启用/停用；没有插件清单或目录。
- 外部播放器：在插件 `plugin.json` 的 `players` 数组里声明。`transport: "plugin"` 时给出 `entry`，入口实现播放器协议（见 [PLUGINS.md](PLUGINS.md)）；也可用 `transport: "mpv_ipc" | "vlc_http" | "launch"` + `executable` 直接复用内置传输驱动已安装的播放器。应用内「添加插件」表单可完成同样的声明。
- 全新的控制方式才需要扩展 `PlayerTransport`（Rust 枚举 + `ManifestTransport` 的 `TryFrom`/`From` + 前端 `PluginTransport` 与 `FORM_TRANSPORTS`），并同步 `infrastructure/player` 的工厂、前端 `PLAYER_TRANSPORTS` 与 picker 展示。

不要把传输类型判断散落到页面或字符串比较里。

### 替换存储或设置载体

- 设备设置：实现 `SettingsStore`。
- 前端偏好：实现 `StoragePort`。
- 插件目录/状态：实现 `PluginCatalog`。

实现类放 `infrastructure/`，应用层只依赖端口。

### 新增接收页通信方式

接收页通过 `ReceiverApi` 端口隔离传输实现：当前是同源 HTTP，可替换成测试替身或未来的内嵌 IPC。页面模块不得直接依赖 Tauri 或存储实现。

### 新增插件事件

1. 在 `domain::PluginEventKind` 增加事件名。
2. 在 `PluginEventSink` 中把领域事件收敛到新事件。
3. 更新 `docs/PLUGINS.md` 的事件表与示例。
4. 不兼容变更提升 `PLUGIN_API_VERSION`，不要保留旧协议分支。

### 新增界面语言

1. 在 `src/domain/locale.ts` 的 `LOCALES` 里加入语言标识。
2. 在 `src/i18n/locales/` 增加与 `zh-CN.json` 键结构完全一致的资源文件。
3. 在 `src/i18n/index.ts` 的 resources 中注册该资源。
4. 如果语言名称需要在界面展示，使用该语言自己的原生名称，不从中文翻译。
5. 在设置页增加语言选择；`LanguageProvider` 会自动把偏好同步给 `react-i18next`。

不要另写一套翻译函数，也不要为不同语言复制业务代码。所有界面文案统一通过 `react-i18next` 资源读取。

## 发布前约束

- 不添加旧字段、旧存储键、旧窗口路由或旧插件版本的分支。
- 契约变更必须同时更新 Rust `serde` 类型、TypeScript `contracts` 与测试。
- 新增抽象只在存在真实替换点或明确扩展方向时引入；禁止为了“看起来分层”增加空转发层。
