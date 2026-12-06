# 插件

LumaCast 的插件是**外部进程**：不需要重新编译应用，也不加载第三方代码到应用进程里。一个插件只做一件事，在创建时二选一：

- **事件订阅**：事件发生时，LumaCast 以独立进程启动入口文件，把一段 JSON 写入它的标准输入，等待进程退出（或超时后结束它）。
- **播放器声明**：在 `players` 数组中声明一个或多个播放器。每个播放器要么实现插件自己的播放器协议（常驻进程，通过 stdin/stdout 与 LumaCast 通信），要么直接选用内置传输方式（`mpv_ipc`、`vlc_http`、`launch`）驱动用户已安装的播放器。

插件与播放器适配器是两层：插件是带清单、目录和启用状态的生命周期单元；播放器适配器只是投屏目标。完整版内置 MPV 与浏览器接收，Lite 版只内置浏览器接收；它们都没有插件外壳，见 [CONFIGURATION.md](CONFIGURATION.md)。应用的播放器目录由内置适配器与已启用插件的声明合并而成，设置里没有播放器列表。

外部插件默认全部关闭，只有用户在「插件」页明确启用后才会执行。首次启用会先要求确认信任：插件是外部进程，以当前用户权限运行，LumaCast 不提供沙箱。确认后插件的 id 会记入 `plugins.json` 的 `trusted`，之后的开关不再重复询问。信任绑定到插件当时的内容：`plugin.json` 与所有声明的入口脚本会记录一个 SHA-256 指纹，这些文件一旦变化（包括在应用内脚本编辑器里保存），插件会自动回到未信任并停用，需要重新确认。插件卡片上的「取消信任」可以随时主动撤销，撤销会同时停用插件。指纹只覆盖 `plugin.json` 与声明的入口文件，不覆盖入口脚本再加载的同目录依赖；修改这些依赖不会自动撤销信任。信任是对入口代码的授权，不是整目录防篡改。内置适配器默认启用，可以在「插件」页的「内置播放器」区域停用。

「插件」页右上角的「添加插件」先弹出类型选择：**事件插件**（只订阅事件）或**播放器插件**（只提供播放器）。随后打开的表单只显示该类型需要的部分：① 基本信息（名称、版本、说明），② 订阅事件（带说明的事件复选框与入口脚本）或播放器（控制方式、可执行文件、参数与代理）。事件复选框会显示事件名、触发时机和常见用途，不需要先查文档；事件入口下方可以直接展开查看脚本收到的 JSON。表单保存后写入 `plugins/<id>/plugin.json` 并立即重新扫描。类型在创建后固定：编辑时只显示该类型自己的字段，不能把事件插件改成播放器插件（要换用途就新建一个）。也可以手动放置插件文件夹后点「重新扫描」。

「导入插件」支持两种来源：包含 `plugin.json` 的文件夹，或 `.zip` 压缩包（压缩包根目录或单一顶层文件夹里有 `plugin.json`）。导入会复制到插件目录，保持关闭且未信任；不会执行、也不会自动启用。为避免误导入，压缩包与文件夹都不允许符号链接，最多 256 个文件、总计 16 MB，路径不能跳出插件目录。

事件插件卡片上有「运行一次」按钮：它在插件已启用时用一条合成的 `playback.started` 事件（含空的会话快照）真实执行一次入口脚本，并把结果写入「上次运行」。测试同样受超时限制，不会绕过权限或环境。

播放器插件对应的是「测试播放器协议」：在启用状态下启动第一个 `plugin` 传输方式的播放器进程，发送一次 `snapshot` 请求；只要收到带相同 `id` 的合法响应就算握手成功（响应的 `ok:false` 与错误文本也会显示在输出里）。不需要真的投屏。使用内置传输方式（`mpv_ipc`、`vlc_http`、`launch`）的播放器没有可握手的协议进程，不能这样测试。

表单不要求填写 id：新建时插件 id 由名称自动生成（小写 ASCII，非 ASCII 字符按分隔符处理，重名时追加短后缀），播放器 id 同样由显示名称生成并在插件内去重；编辑时沿用已有 id。可执行文件一栏可直接填写 PATH 中的程序名或绝对路径，也可用「选择文件」按钮调用系统文件选择器。入口脚本不是输入框：事件插件的「打开编辑器」和每个播放器脚本的「打开编辑器」会先保存插件（在磁盘上创建 `main.<ext>` / `<播放器id>.<ext>` 起始脚本），再打开内置编辑器定位到该文件。起始脚本扩展名随平台：Windows 为 `.ps1`，其它平台为 `.sh`。

插件行上的「编辑脚本」（代码图标）打开内置脚本编辑器，列出插件目录里的文本文件，按扩展名高亮（PowerShell、Python、JavaScript、JSON 等），可以直接新建、修改并保存；保存后自动重新扫描，新脚本立即生效。`plugin.json` 只能通过插件表单修改，避免两个视图不一致。

## 目录结构

插件放在应用配置目录下的 `plugins/` 中，每个插件一个文件夹：

```text
plugins/
└─ lookie.hello/
   ├─ plugin.json
   └─ hello.ps1
```

Windows 配置目录通常是 `%APPDATA%\lookie.lumacast\`，因此插件目录是：

```text
%APPDATA%\lookie.lumacast\plugins\
```

「插件」页会显示实际路径，并提供「打开插件目录」。启用状态保存在同级的 `plugins.json` 中，格式为：

```json
{
  "enabled": ["plugin.id"],
  "trusted": ["plugin.id"],
  "fingerprints": {
    "plugin.id": "9f2c…（plugin.json 与入口脚本的 SHA-256）"
  },
  "builtin_players_disabled": ["builtin:browser"]
}
```

`enabled` 列出启用的外部插件；`trusted` 列出用户确认过可以运行代码的插件，首次启用前必须存在；`fingerprints` 记录授予信任时清单与入口脚本的内容指纹，用于发现后续改动；`builtin_players_disabled` 列出被停用的内置播放器适配器（未列出即启用）。旧版本里的 `builtinDisabled`、`builtin` 字段会被忽略。升级时，此前已经启用的插件会自动视为已信任，并以升级后首次扫描到的文件内容作为指纹基线，不需要重新确认。插件运行期间自己写出的文件（日志、缓存等）不在指纹范围内，不会因此撤销信任。

修改清单或新增文件夹后，点击「重新扫描」。重新扫描不会执行插件。

插件目录里的其它文件由插件自己管理。`config.json` 没有特殊语义，预留给插件保存自己的配置：可以在内置脚本编辑器里修改，表单不会读写它；LumaCast 不校验其结构，也不提供配置界面。

## plugin.json

```json
{
  "id": "lookie.hello",
  "name": "Hello World",
  "version": "1.0.0",
  "description": "把收到的播放事件追加到 events.log。",
  "apiVersion": 1,
  "entry": "hello.ps1",
  "args": [],
  "events": ["playback.started", "playback.stopped"],
  "timeoutMs": 3000
}
```

| 字段          | 必填 | 说明                                                                                               |
| ------------- | ---- | -------------------------------------------------------------------------------------------------- |
| `id`          | 是   | 唯一标识，1–64 位，只能包含字母、数字、`.`、`_`、`-`，且以字母或数字开头。                         |
| `name`        | 是   | 显示名称。                                                                                         |
| `version`     | 是   | 插件版本，自由字符串。                                                                             |
| `description` | 否   | 显示在插件卡片中的说明。                                                                           |
| `apiVersion`  | 否   | 目前只支持 `1`，默认 `1`。                                                                         |
| `entry`       | 否   | 事件入口，相对插件目录；不允许绝对路径或跳出插件目录。订阅 `events` 时必填，只声明播放器时可省略。 |
| `args`        | 否   | 启动入口文件时追加的参数，最多 32 项。                                                             |
| `events`      | 否   | 订阅的事件名，至少一个；未知事件会让清单无效。`events` 与 `players` 必须且只能声明一项。           |
| `players`     | 否   | 播放器声明数组，最多 8 项；每项见[播放器声明](#播放器声明)。与 `events` 互斥。                     |
| `timeoutMs`   | 否   | 单次执行超时，默认 `5000`，会被限制在 `500–60000` 之间。                                           |

入口文件支持：

- Windows：`.exe`、`.com` 直接启动；`.cmd` / `.bat` 通过 `cmd /C`；`.ps1` 通过 `powershell -NoProfile -NonInteractive -ExecutionPolicy Bypass -File`。
- macOS / Linux：任何可执行文件；`.sh` 额外通过 `sh` 启动，避免依赖可执行位。
- 这些解释器选择集中在 `src-tauri/src/platform.rs` 的 `plugin_command`，插件管理器只传入入口路径。

路径会先规范化，再校验必须位于插件目录内。

## 事件

表单和脚本编辑器都能直接看到这张表（每项附带用途说明）。完整列表：

| 事件               | 触发时机                             |
| ------------------ | ------------------------------------ |
| `playback.started` | 用户选定播放方式，或投屏切到新媒体。 |
| `playback.paused`  | 播放中 → 暂停。                      |
| `playback.resumed` | 暂停/停止 → 播放。                   |
| `playback.stopped` | 播放中/暂停 → 停止或回到无媒体状态。 |
| `volume.changed`   | 音量或静音状态变化。                 |
| `device.started`   | DLNA 服务启动。                      |
| `device.stopped`   | DLNA 服务停止。                      |

位置每 750ms 的进度更新**不会**触发事件，避免插件被高频调用。

## 播放器声明

`players` 是一个数组，一个插件可以声明多个播放器。每个播放器用 `transport` 选择协议：

- `plugin`（默认）：插件自己的常驻进程，实现下面的[播放器协议](#播放器协议)，由 `entry` 指定入口脚本。
- `mpv_ipc`：内置传输方式，直接以命名管道 JSON IPC 驱动 mpv，由 `executable` 指定用户安装的 mpv 程序（绝对路径或 PATH 中的名字）。
- `vlc_http`：内置传输方式，通过 VLC 的 HTTP 接口驱动 VLC，`executable` 指向 `vlc`。
- `launch`：内置传输方式，仅按参数启动程序、不做播放控制，`executable` 指向任意播放器。

`browser` 传输方式由应用内置的浏览器接收适配器使用，插件清单不提供该选项。表单中的「控制方式」下拉即对应这些取值；选择内置传输方式时可直接填写 `executable`，也可用「选择文件」按钮选取。

```json
{
  "id": "lookie.mpv-plus",
  "name": "MPV Plus",
  "version": "1.0.0",
  "entry": "player.ps1",
  "events": [],
  "players": [
    {
      "id": "mpv-plus",
      "name": "MPV Plus",
      "entry": "player.ps1",
      "args": ["--extra"]
    },
    {
      "id": "vlc",
      "name": "VLC",
      "transport": "vlc_http",
      "executable": "vlc"
    }
  ]
}
```

只声明播放器、不订阅事件时，`events` 可以为空数组，顶层 `entry` 可以省略。

只接入已安装的 mpv 时，播放器声明可以写成：

```json
{
  "id": "mpv",
  "name": "MPV",
  "transport": "mpv_ipc",
  "executable": "C:\\Program Files\\mpv\\mpv.exe"
}
```

| 字段           | 必填               | 说明                                                                                                                                                         |
| -------------- | ------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `id`           | 是                 | 插件内唯一的播放器 id，规则同插件 `id`。最终适配器 id 为 `plugin:<插件id>:<播放器id>`。                                                                      |
| `name`         | 是                 | 显示名称。                                                                                                                                                   |
| `transport`    | 否                 | `plugin`（默认）/ `mpv_ipc` / `vlc_http` / `launch`；未知值会让该播放器声明无效。                                                                            |
| `entry`        | `plugin` 时必填    | 相对插件目录的入口文件，必须是插件目录内的文件。                                                                                                             |
| `executable`   | 内置传输方式时必填 | 绝对路径，或 PATH 中的程序名；`plugin` 传输方式下忽略。                                                                                                      |
| `args`         | 否                 | 启动播放器时追加的参数，最多 32 项；支持 `{uri}`、`{title}` 占位。                                                                                           |
| `proxy`        | 否                 | 默认 `false`；为 `true` 时媒体经应用本地转发端点 `GET /player/stream/{token}` 交给播放器。                                                                   |
| `capabilities` | 否                 | 可选控制能力数组：`pause`、`seek`、`volume`、`mute`、`speed`、`snapshot`。省略表示全部支持，显式 `[]` 表示只支持加载、播放与停止；未知值会被忽略并记录警告。 |

- 只有**已启用**且清单有效的插件才会贡献播放器；禁用或损坏的插件不贡献任何播放器。
- 单个播放器声明无效（id 非法、重名、`name` 为空、传输方式未知、`plugin` 缺 `entry` 或内置传输方式缺 `executable`、入口越界）时只跳过该项并记录警告，不影响同一插件的其它播放器。
- 目录合并顺序为：完整版 `builtin:mpv`、`builtin:browser` 在前，Lite 版只有 `builtin:browser`；外部插件按插件 id 排序在后。合并后最多 8 项，超出部分丢弃。
- 内置适配器出现在「插件」页的「内置播放器」区域（带「内置」标签），可以停用或重新启用。它们没有磁盘目录，不参与「重新扫描」。
- `plugin` 传输方式的播放器进程以插件目录为工作目录启动，解释器选择与事件入口一致（`platform::plugin_command`）；内置传输方式直接启动 `executable`，不经过插件目录。
- `capabilities` 决定 LumaCast 是否会向 `plugin` 播放器发送对应命令。未声明的可选命令不会写入 stdin，也不会重启或启动播放器进程，只更新应用自己的会话状态；`snapshot` 未声明时轮询直接返回最近一次快照。投屏选择器会列出该播放器支持的控制能力。

### 播放器协议

播放器进程在整个播放会话期间保持运行，通过 **stdin/stdout 上的逐行 JSON** 通信。每行一个 JSON 对象，UTF-8。

请求由 LumaCast 写入 stdin，必带自增 `id`：

```json
{
  "id": 1,
  "command": "load",
  "uri": "http://192.168.0.2:8000/movie.mp4",
  "title": "演示影片",
  "startSecs": 0
}
```

| `command`  | 附带字段                                 | 说明                                |
| ---------- | ---------------------------------------- | ----------------------------------- |
| `load`     | `uri`、`title`（可为 null）、`startSecs` | 加载媒体并从 `startSecs` 开始播放。 |
| `play`     | —                                        | 继续播放。                          |
| `pause`    | —                                        | 暂停。                              |
| `stop`     | —                                        | 停止并释放当前媒体。                |
| `seek`     | `positionSecs`                           | 跳转进度（秒）。                    |
| `volume`   | `volume`（0–100）                        | 设置音量。                          |
| `mute`     | `muted`                                  | 静音/取消静音。                     |
| `speed`    | `speed`（0.1–4）                         | 播放倍速。                          |
| `snapshot` | —                                        | 请求当前播放状态。                  |

对每个请求，播放器必须在 stdout 写回一行带**相同 `id`** 的响应：

```json
{
  "id": 1,
  "ok": true,
  "snapshot": {
    "state": "playing",
    "uri": "http://…",
    "title": "演示影片",
    "durationSecs": 600,
    "positionSecs": 0,
    "speed": 1,
    "volume": 80,
    "muted": false
  }
}
```

- `ok: false` 时可带 `error` 字符串，LumaCast 会把它作为播放器错误上报。
- `snapshot` 可选；带上时 LumaCast 以它为准更新进度、音量与状态。字段：`state`（`playing` / `paused` / `stopped` / 其它视为无媒体）、`uri`、`title`、`durationSecs`、`positionSecs`、`speed`、`volume`、`muted`。
- 播放器也可以随时主动写出一行**不带 `id`** 的事件来推送状态，LumaCast 会更新快照：

```json
{ "event": "state", "snapshot": { "state": "paused", "positionSecs": 42 } }
```

- 单次请求超时为 10 秒；超时或进程退出视为失败，LumaCast 会按需重新启动进程。
- 轮询 `snapshot` 时如果进程已退出，LumaCast 不会为轮询而重启它，只返回最近一次快照。
- 无法识别的输出行会被忽略，不会中断协议；播放器协议不采集日志，需要日志时请写文件（stderr 仍会被丢弃）。
- 播放器退出码、超时与错误只影响当前播放，不会禁用插件。

## 输入格式

每次执行都会在标准输入收到一个 JSON 对象（UTF-8，写入后关闭 stdin）：

```json
{
  "apiVersion": 1,
  "event": "playback.started",
  "timestamp": "2026-12-05T08:30:00Z",
  "session": {
    "uri": "http://192.168.0.2:8000/movie.mp4",
    "title": "演示影片",
    "metadata": "<DIDL-Lite>...</DIDL-Lite>",
    "durationSecs": 600,
    "positionSecs": 0,
    "state": "playing",
    "speed": 1,
    "updatedAt": "2026-12-05T08:30:00Z"
  },
  "volume": 80,
  "muted": false,
  "deviceRunning": true
}
```

`session` 是触发事件时的会话快照；`volume.changed` 事件的 `volume` / `muted` 是新值。

## 执行约定

- 每个插件每个事件启动一个独立进程。事件按到达顺序进入该插件的 FIFO 队列，由单个工作线程串行执行：同一插件不会有两个进程同时运行，慢插件也不会让自己的事件乱序。
- 每个插件最多排队 32 个事件，队列满时丢弃新事件；不同插件之间并行，全局同时执行的任务上限为 8 个，超出的插件任务等有空闲槽位再执行。
- 标准输出与标准错误分别保留末尾 8 KB，随「上次运行」显示在插件卡片上；只保存在内存中，重新扫描会保留，重启应用后清空。
- 退出码非 0 视为失败；「上次运行」显示事件名、耗时、退出码、是否超时，以及 stdout/stderr 末尾。失败不会自动重试，也不会禁用插件；只有清单无法解析或校验失败时才会禁用启用开关。
- 超时后进程会被强制结束。
- 表单的「高级」区域可以直接修改事件插件的 `timeoutMs` 和 `plugin` 播放器的 `capabilities`（省略 = 全部支持，全不选 = 仅加载、播放与停止）。表单没有展示的字段（例如 `apiVersion`）会原样保留，不会被重置为默认值；这些字段也仍可手写进 `plugin.json`。
- 事件是「至多一次」：应用退出、队列溢出或插件执行失败时不会补发。

## 示例插件

仓库中的 `examples/plugins/hello` 是一个 PowerShell 示例：

1. 把整个文件夹复制到插件目录。
2. 在「插件」页点击「重新扫描」并启用。
3. 投屏或调整音量。
4. 查看插件目录下的 `hello/events.log`。

```powershell
$payload = [Console]::In.ReadToEnd()
Add-Content -LiteralPath (Join-Path $PSScriptRoot "events.log") -Value $payload -Encoding UTF8
```

## 安全说明

插件以当前用户权限运行，能访问当前用户能访问的一切资源。首次启用会显示确认；导入的新插件始终保持未信任，直到用户明确允许；「取消信任」会立即停用插件。信任与清单及入口脚本的内容绑定：修改这些文件会让插件自动回到未信任，避免在已授权的 id 下换成另一份代码继续运行。但指纹不覆盖入口脚本再加载的其它文件（同目录库、数据文件、子进程等），它保证的是“入口没有被替换”，不是整目录防篡改。启用前请确认插件来源可信；不确定时保持关闭。LumaCast 只负责路径校验、超时与错误展示，不提供沙箱。

## 扩展 API

插件 API 版本通过 `apiVersion` 声明。发布前可以直接演进协议；公开发布后，不兼容的变更会提升版本号，插件会收到「不支持的 apiVersion」错误而不是静默失败。
