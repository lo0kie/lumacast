# 配置

LumaCast 把配置分成两份，互不混用：

- **设备设置**（名称、端口、自启动、最小化）由 Rust 独占，保存在 `app_config_dir()/settings.json`。应用启动时先加载它，再启动 DLNA；不依赖任何窗口是否加载。
- **外观偏好**（主题、语言）只属于界面，保存在前端的 Preferences 存储中（Tauri 为 SQLite `kv`，浏览器为 `localStorage`）。

设置页修改设备设置后会下发并立即持久化；不需要编辑配置文件。

## 设备设置

| 字段             | 类型    | 默认值       | 说明                                                                                                            |
| ---------------- | ------- | ------------ | --------------------------------------------------------------------------------------------------------------- |
| `friendlyName`   | string  | `LumaCast`   | 手机投屏列表中显示的名称；去空格，最长 64 字符，空值回退默认                                                    |
| `httpPort`       | number  | `38080`      | DLNA HTTP 端口，范围 0–65535；`0` 表示由系统分配                                                                |
| `autoStart`      | boolean | `false`      | 登录后自动启动；通过 Tauri autostart 插件写入系统启动项                                                         |
| `startMinimized` | boolean | `false`      | 启动时只保留托盘图标，不显示主窗口                                                                              |
| `showShortcut`   | string  | `Ctrl+Alt+L` | 唤出/隐藏主窗口的全局快捷键；至少包含一个修饰键（`Ctrl` / `Alt` / `Shift` / `Super`）与一个主键。无效值回退默认 |

窗口被收进托盘或最小化后，有三个入口可以把它找回来：托盘图标（左键或菜单「显示主窗口」）、再次启动应用（单实例插件转发），以及全局快捷键。默认组合为 `Ctrl+Alt+L`，可在设置页录制修改；窗口已显示时按下该组合键会隐藏窗口。快捷键在 Rust 侧注册，不占用前端键盘事件。

示例：

```json
{
  "friendlyName": "客厅电视",
  "httpPort": 38080,
  "autoStart": false,
  "startMinimized": false,
  "closeToTray": true
}
```

设置文件只保存设备本身。播放器不写入设置：目录由应用内置适配器（完整版为 MPV + 浏览器接收，Lite 版只有浏览器接收），加上外部插件在 `plugin.json` 的 `players` 中声明的播放器组成，见 [PLUGINS.md](PLUGINS.md)。旧版本设置文件里的 `players` 字段在加载时会被忽略。

## 外观偏好

| 字段               | 类型                                             | 默认值        | 说明                                  |
| ------------------ | ------------------------------------------------ | ------------- | ------------------------------------- |
| `theme.mode`       | `system` / `light` / `dark`                      | `system`      | 主题模式；`system` 跟随系统并实时切换 |
| `theme.accent`     | `blue` / `violet` / `emerald` / `amber` / `rose` | `blue`        | 强调色                                |
| `theme.density`    | `compact` / `comfortable` / `spacious`           | `comfortable` | 间距密度                              |
| `theme.fontFamily` | `system` / 系统字体名称                          | `system`      | `system` 使用界面默认字体栈           |
| `theme.fontScale`  | number                                           | `1`           | 字号缩放，0.85–1.3，步长 0.05         |
| `theme.appScale`   | number                                           | `1`           | 全局缩放，0.85–1.3，步长 0.05         |
| `language`         | `system` / `zh-CN`                               | `zh-CN`       | `system` 跟随系统并回退到简体中文     |

## 存储位置

| 环境               | 位置                                                                                                   |
| ------------------ | ------------------------------------------------------------------------------------------------------ |
| 设备设置（Rust）   | `app_config_dir()/settings.json`                                                                       |
| 外观偏好（Tauri）  | `%APPDATA%\\lookie.lumacast\\lumacast.db`，表 `kv`                                                     |
| 外观偏好（浏览器） | `localStorage`，键前缀 `lumacast:`                                                                     |
| 设备 UDN           | `app_config_dir()/udn.txt`，首次启动生成，请勿随意删除                                                 |
| 插件启用状态       | `app_config_dir()/plugins.json`（`enabled` + `trusted` + `fingerprints` + `builtin_players_disabled`） |
| 外部插件           | `app_config_dir()/plugins/<id>/plugin.json`                                                            |
| 运行日志（生产）   | `%LOCALAPPDATA%\LumaCast\logs\`，文件按天滚动                                                          |

主窗口位置与大小不做持久化：每次启动按 `tauri.conf.json` 里的默认尺寸居中显示；可见性仍由 `startMinimized` 决定。

开发构建的 Rust 日志写入 stderr；生产构建写入上述日志目录。前端与浏览器接收页的日志显示在 DevTools，生产构建只保留 `warn` / `error`。日志只记录生命周期与异常，不写入逐秒进度或协议请求细节。

数据库结构由 Rust 端启动时创建：

```sql
CREATE TABLE IF NOT EXISTS kv (
  key TEXT PRIMARY KEY NOT NULL,
  value TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
```

## 网络

| 用途           | 默认值                                         |
| -------------- | ---------------------------------------------- |
| SSDP 组播地址  | `239.255.255.250:1900`（UDP）                  |
| 设备描述       | `http://<局域网IP>:<httpPort>/description.xml` |
| SSDP 通告周期  | 15 秒                                          |
| SSDP `max-age` | 90 秒                                          |
| 启动时通告轮数 | 3 轮，间隔 200 ms                              |
| GENA 事件推送  | 每秒检查一次 `LastChange`                      |

- HTTP 服务监听 `0.0.0.0`，因此同一局域网内的手机可以发现并控制它。
- 启动时会优先选择真实局域网网卡，并过滤 VirtualBox、Hyper-V、Docker、VPN/TUN 等虚拟网卡。
- **SSDP 为每块局域网网卡各开一个发送 socket，用 `IP_MULTICAST_IF` 钉死组播出口。**
  这样即使本机装了 Hyper-V / Docker / VPN，通告也从真实网卡发出；`LOCATION` 里的地址
  跟着出口网卡走，控制端才路由得回去。单靠默认路由时，组播常常从虚拟网卡出去，
  手机就永远看不到设备。
- 收到 M-SEARCH 时，优先用与来源同子网的网卡单播回复；来源不在任何子网内则不回复，
  避免给出一个控制端无法访问的地址。
- `httpPort` 被占用时，运行时会自动改用随机端口，设置页/仪表盘显示实际端口。
- SSDP 绑定失败时只关闭自动发现，HTTP 控制仍然可用。
- Windows 首次运行会弹出防火墙提示，请允许“专用网络”。如果手机搜不到设备，优先检查防火墙、AP 隔离和是否在同一子网。
- 本应用面向可信局域网，不提供认证或 TLS；不要把端口暴露到公网。

## 播放器

播放器目录 = 应用内置适配器 + 已启用插件声明的播放器。设置页不提供播放器列表。内置适配器没有插件外壳，在「插件」页的「内置播放器」区域单独启用/停用：

| 来源 | 适配器 id         | 名称       | 传输方式  | 控制能力                           | 说明                                         |
| ---- | ----------------- | ---------- | --------- | ---------------------------------- | -------------------------------------------- |
| 内置 | `builtin:mpv`     | MPV        | `mpv_ipc` | 播放/暂停/停止/进度/音量/静音/倍速 | 仅完整版；使用随包 mpv，由应用托管无边框窗口 |
| 内置 | `builtin:browser` | 浏览器接收 | `browser` | 由接收页 `<video>` 处理            | 在默认浏览器打开 `/receiver`，无需可执行文件 |

外部插件可在清单中声明自己的播放器：用 `transport` 选择 `plugin`（插件自己的进程，协议见 [PLUGINS.md](PLUGINS.md)），或直接选用内置的 `mpv_ipc` / `vlc_http` / `launch` 并给出 `executable`，驱动用户已安装的 mpv、VLC 或其它播放器。Lite 版不随包分发 mpv；需要时在播放器插件中填写 mpv 可执行文件地址并选择 `mpv_ipc`。选择器与仪表盘只列出已启用的适配器；目录上限 8 项，内置在前。停用内置播放器后它仍保留在目录中（`enabled=false`），只是不再出现在选择器里，可随时重新启用。「插件」页的「添加插件」先选择类型（事件插件 / 播放器插件），表单只显示该类型需要的部分；一个插件只做一种事，类型创建后不可更改。事件以带说明的复选框呈现。表单不需要手填 id：插件 id 与播放器 id 都由名称自动生成。可执行文件可直接填写 PATH 中的程序名或绝对路径，也可用系统文件选择器选取；入口脚本通过「打开编辑器」在内置编辑器中编辑（保存表单时会自动创建起始脚本）。插件行上的「编辑脚本」也用内置编辑器直接修改插件目录里的文本文件。

- **选择流程**：首次投屏或当前没有活动目标时，独立的“选择播放器”窗口会列出所有已启用插件声明的播放器；选定后，切换视频会沿用同一目标。
- “仅启动”传输（`launch`）仍会响应 DLNA 的停止（关闭进程）；应用没有控制通道读取真实进度，位置固定返回 `0`，不再按墙上时间估算。暂停、拖动和音量需要在播放器窗口内操作。
- **状态真相**：mpv/VLC/插件播放器的进度与音量以播放器快照为准。应用只在收到手机/DLNA 命令时下发 `seek` / `set_volume` / `set_mute`，命令成功后立即回读快照并采用播放器实际值，不保存“请求值”，也不做乐观更新。浏览器接收以页面 `<video>` 为准，页面通过 `/api/progress` 与 `/api/transport` 回报。
- **代理转发**：播放器声明中的 `proxy` 默认关闭。启用后，应用生成一个带随机令牌的本地地址 `GET /player/stream/{token}`，把当前会话的本地文件或 HTTP(S) 单文件转给播放器，支持 Range 拖动。HLS（`.m3u8`）不会经过转发，仍由播放器直接加载，避免分片地址失效。
- 转发端点只服务当前会话，不暴露任意 URL；令牌每次启动随机生成。
- 完整版内置 MPV 从安装目录的 `mpv/mpv.exe` 启动，使用 `--no-border --show-in-taskbar=no` 由应用托管播放窗口；Lite 版只使用用户声明的 `mpv_ipc` 播放器。
- `mpv_ipc` 播放器由用户配置的 `executable` 启动，参数包含 `--idle=yes --no-terminal --force-window=yes --keep-open=yes --input-ipc-server=...`。Windows IPC 使用命名管道 `\\.\pipe\lumacast-<id>`；Unix 使用临时目录中的 socket。
- 外部插件声明的播放器可选 `plugin`（常驻进程 + 行 JSON 协议），或 `mpv_ipc` / `vlc_http` / `launch`（内置传输，`executable` 指向已安装的播放器）。
- 播放器是否可用由 Rust 探测可执行文件决定；设置 `LUMACAST_MOCK_PLAYER=1` 可强制使用内存模拟播放器，便于无播放器环境调试。

### 跨平台状态

- 当前只实现 Windows。macOS / Linux 的默认播放器路径、`command -v` 探测和 Unix socket IPC 分支已经预留，但内部播放器仍会拒绝启动；浏览器接收不受影响。
- 平台判断集中在 Rust 的 `platform.rs`（`supports_internal_players`）和前端 `src/config/desktop.ts` 的 `ACTIVE_PLAYER_PLATFORM`。新增平台时不要在各适配器里直接写 `cfg!(windows)`。
- `platform.rs` 同时收口了所有非播放器差异：系统默认程序打开（URL / 文件 / 插件目录）、插件入口解释器（Windows 脚本 / Unix `.sh`）、网卡命名偏好、SSDP socket 选项、托盘左键行为。其余模块只调用这些函数。
- 前端 `src/config/desktop.ts` 的 `TITLEBAR_POLICY` 决定是否绘制自定义窗口按钮、是否双击最大化以及为原生窗口按钮预留的左侧空间；当前 Windows 使用自定义按钮，macOS 预设为隐藏自定义按钮并预留 traffic lights 空间。
- 新增平台还需要补平台专用的 Tauri 配置（macOS 的 `decorations: true` 与 traffic lights；Linux 的窗口装饰）、打包目标与 CI runner；`tauri.conf.json` 当前只按 Windows/Linux 的自定义标题栏配置。
- macOS 的 `.app` 包通常需要通过 `open -a` 启动，而不是直接执行包内二进制；`open` 启动后拿不到播放器进程句柄，因此停止/关闭语义也要在该平台的启动层补上。实现时应同时验证 `LaunchPlayer` 与 `VlcPlayer`。
- 主窗口位置、配置、数据库与自启动都已通过 Tauri 插件处理，不需要额外的平台路径判断。

## 浏览器接收

除本机播放器外，局域网内的浏览器也可以作为接收端：

```text
http://<局域网IP>:<httpPort>/receiver
```

- 首次投屏或当前没有活动目标时，桌面端会弹出一个独立的 Tauri “选择播放器”窗口（不是主窗口里的对话框）；窗口无标题栏、固定为 9:16 且不可调整大小、不显示在任务栏中，失去焦点会自动关闭。选择某个播放器后才会启动对应的播放器，选择「浏览器接收」后用系统默认浏览器打开该地址，选择「忽略本次投屏」会清空待选会话。关闭该窗口等同于忽略本次投屏。已有活动目标时，手机切换视频会直接沿用该目标，不再弹窗。
- 页面每秒读取 `/api/status`，把手机投屏的播放状态、进度和音量同步到 HTML5 播放器。
- 接收页只有一个全屏 `<video controls>`：不渲染标题、状态栏或提示条，播放/暂停、拖动进度、音量、静音与全屏全部交给浏览器原生控件。
- 播放/暂停、进度、音量和静音变化会通过 `POST /api/transport` 回传给同一套运行时，播放进度还会以约 2 秒一次的频率通过 `POST /api/progress` 回报，供桌面端和 DLNA 控制器显示。
- 手机端发起的播放、暂停、进度和音量变化仍会同步到浏览器；页面只在这些值真正变化时调整播放器，不会每秒覆盖视频控件。
- 本地媒体（`file:///` 或绝对路径，例如桌面端的“播放到设备”）和 HTTP(S) 直链都由桌面端通过 `GET /receiver/media` 同源转流给浏览器，支持拖动进度，避免浏览器的 CORS / ORB 拦截；只转发当前会话。HLS 清单仍由浏览器直接请求源站。
- HLS（`.m3u8`）由内嵌的 hls.js 1.7.4 播放；Safari 等原生支持 HLS 的浏览器会直接交给 `<video>`。播放组件从 `/receiver-hls.js` 同源加载，不依赖 CDN。
- HLS 的清单和分片仍由浏览器直接向源站请求，因此源站必须允许跨域（CORS）；被拒绝时页面会提示改用桌面播放器。签名地址、DRM 或需要特殊请求头的源也可能无法在浏览器播放。
- 只支持浏览器能解码的格式（通常是 MP4 / H.264 / AAC）；MKV、HEVC 等请继续使用桌面播放器。
- 浏览器可能需要一次点击才能开始播放（自动播放策略），页面会显示「点击播放」。
- 该接口只返回会话和音量，不暴露设置；和 DLNA 一样仅适用于可信局域网。

## 插件

外部插件默认关闭，在「插件」页启用后才运行。插件目录通常为 `%APPDATA%\lookie.lumacast\plugins\`；每个插件一个文件夹，至少包含 `plugin.json` 与入口文件。

插件清单字段、支持的事件、stdin JSON 格式、播放器声明协议、超时与安全约定见 [PLUGINS.md](PLUGINS.md)。示例位于 `examples/plugins/hello`。

## 环境变量

| 变量                                 | 作用                                                                            |
| ------------------------------------ | ------------------------------------------------------------------------------- |
| `LUMACAST_MOCK_PLAYER`               | 设置为任意值时使用 `MockPlayer`，不启动播放器                                   |
| `RUST_LOG`                           | tracing 过滤，例如 `RUST_LOG=lumacast=debug`；开发默认 `debug`，生产默认 `info` |
| `TAURI_DEV_HOST`                     | Vite/Tauri 移动端或远程开发时的主机名；桌面开发通常不需要                       |
| `TAURI_SIGNING_PRIVATE_KEY`          | 发版构建时的私钥路径；仅打更新包需要，见 [RELEASE.md](RELEASE.md)               |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | 上一个变量对应私钥的口令                                                        |

## 常用命令

```powershell
pnpm install
pnpm run dev          # 浏览器模式（mock IPC + localStorage）
pnpm run tauri:dev    # 桌面开发模式（真实 DLNA + 播放器）
pnpm run verify       # 全部检查与构建
pnpm run build:app          # 完整版 → artifacts/full/
pnpm run build:app --lite   # Lite 版 → artifacts/lite/
pnpm run build:app --all    # 两个版本都构建
pnpm run icons        # 重新生成图标
```

## CI

`.github/workflows/ci.yml` 在以下事件运行：

- push / pull request 到 `main`
- push `v*` tag

前端任务执行格式、lint、类型检查、测试和构建；Windows 桌面任务执行 Rust
格式/lint/测试，构建完整版与 Lite 版并分别复制到 `artifacts/full/` 与
`artifacts/lite/`。tag 构建会校验版本、发布说明和签名，再由独立 release job
附带 GitHub Release。完整版构建前会运行 `scripts/fetch_mpv.py`，按固定哈希
拉取不进入 Git 的 `mpv.exe`。
