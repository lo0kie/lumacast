# 发布与自动更新

关于页的「软件更新」使用 Tauri updater 插件：从发布页读取 `latest.json`，
下载后做签名校验，再交给安装器。本文件说明一次性配置与每次发版的步骤。

## 一次性配置

### 1. 签名密钥

updater 会拒绝没有有效签名的更新包。密钥对已生成在本机：

```
~/.tauri/lumacast.key        # 私钥，绝不能提交到仓库
~/.tauri/lumacast.key.pub    # 公钥，已写入 tauri.conf.json 的 plugins.updater.pubkey
```

私钥口令只保存在密码管理器与 CI Secret 中，仓库不记录。首次发版前如果口令
曾出现在任何共享位置，直接重新生成密钥对。

> [!CAUTION]
> 私钥或口令丢失后，所有已发布的客户端都无法再接受新版本，只能让用户手动重装。
> 备份私钥到至少两个离线位置。

### 2. 构建环境变量

签名时由 CLI 读取，不要写进仓库或 CI 日志：

| 变量                                 | 值                           |
| ------------------------------------ | ---------------------------- |
| `TAURI_SIGNING_PRIVATE_KEY`          | 私钥文件路径，或私钥内容本身 |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | 私钥口令                     |

PowerShell 示例（两个版本一起构建）：

```powershell
$env:TAURI_SIGNING_PRIVATE_KEY = "$env:USERPROFILE\.tauri\lumacast.key"
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = "<从密码管理器读取>"
pnpm run build:app --all
```

`tauri.conf.json` 已开启 `bundle.createUpdaterArtifacts`，构建会同时产出
`.sig` 签名文件和更新包。

### 3. 捆绑的 mpv

完整版需要 `src-tauri/resources/mpv/mpv.exe`。该文件约 117 MiB，超过 GitHub
单文件 100 MiB 限制，因此不进入 Git；许可证与来源文件仍然随仓库保存。

构建完整版前会自动执行 `scripts/fetch_mpv.py`：

- 从 `shinchiro/mpv-winbuild-cmake` 的固定 release 下载压缩包；
- 校验压缩包与解压后 `mpv.exe` 的 SHA256；
- 缓存到 `.cache/mpv/`，未命中时用 7-Zip 或系统 `tar` 解压。

Lite 构建不会下载 mpv。离线环境可提前执行：

```powershell
python scripts/fetch_mpv.py
```

只想验证现有文件时使用 `python scripts/fetch_mpv.py --check`。

## 每次发版

1. 提升 `src-tauri/tauri.conf.json`、`package.json`、`src/contracts/config.ts`、
   `src-tauri/Cargo.toml` 的版本号。
2. 带签名变量执行 `pnpm run build:app --all`，产物分别在
   `artifacts/full/` 与 `artifacts/lite/`。
   构建完成后会同时生成 `artifacts/latest.json` 与
   `artifacts/latest-lite.json`；`--tag` 可覆盖默认的 `v<version>`，
   `--skip-latest` 可跳过清单生成。建议加上
   `--notes-file docs/release-notes/v<version>.md`，把更新说明写进清单（见下节）。
   安装包文件名中的空格会规范化为连字符。GitHub 会把发布资产名里的空格
   改写成点号，保留空格会让清单中的下载地址变成 404。
3. 写好 `docs/release-notes/v<version>.md`，内容不能为空。
4. 提交后推 tag：`git tag v<版本号> && git push origin v<版本号>`。
5. CI 会校验 tag、四处版本号、发布说明和 endpoint，再签名构建、校验清单与
   签名，最后由独立 release job 发布。正常流程不需要手工上传。

CI 不可用时才手动发布：上传两个版本的安装包、对应的 `.sig` 文件，以及两份
清单。清单格式如下：

```json
{
  "version": "0.1.1",
  "notes": "修复……",
  "pub_date": "2026-12-05T08:00:00Z",
  "platforms": {
    "windows-x86_64": {
      "signature": "<LumaCast_0.1.1_x64-setup.exe.sig 的内容>",
      "url": "https://github.com/<owner>/<repo>/releases/download/v0.1.1/LumaCast_0.1.1_x64-setup.exe"
    }
  }
}
```

### 更新说明（notes）

每个版本的说明放在 `docs/release-notes/v<版本号>.md`，用 Markdown 编写。
`--notes-file` 会把它写入 `latest.json` / `latest-lite.json` 的 `notes` 字段；
应用发现新版本后，「更新说明」按钮会按 Markdown 渲染标题、列表、链接、代码块与表格。

- 本地构建：`pnpm run build:app --all --notes-file docs/release-notes/v0.1.0.md`
- CI：打 `v*` tag 时自动读取 `docs/release-notes/<tag>.md`，写入两份清单，
  并作为 GitHub Release 描述。文件缺失或为空会在构建前失败。
- 发布页与应用内使用同一份内容，避免两处说法不一致。

0.1.0 的说明见 `docs/release-notes/v0.1.0.md`。

### 发版说明中的版本差异

两个版本的代码与界面一致，唯一的产品差异是内置播放器：

- **完整版**：随包提供 MPV，安装后即可投屏，支持暂停、进度、音量、静音、倍速与状态同步。
- **Lite 版**：不包含 MPV 及其许可证资源。需要自备播放器（VLC 3+、PotPlayer、MPC-HC/BE 或任意可执行程序），在「插件」页通过播放器插件接入；浏览器接收在两个版本中都可用。
- 自动更新互不串包：完整版读取 `latest.json`，Lite 版读取 `latest-lite.json`。

这三条应写进 `docs/release-notes/v<version>.md`；该文件同时用于 Release 描述、
清单 `notes` 与应用内「更新说明」。应用内「关于」页会给 Lite 版显示 `Lite`
徽章，「插件」页的内置播放器区域也会提示 Lite 版不含内置 MPV。

## 端点

完整版使用 `tauri.full.conf.json` 中的更新端点，Lite 版使用
`tauri.conf.json` 中的更新端点：

```
https://github.com/lo0kie/lumacast/releases/latest/download/latest.json
https://github.com/lo0kie/lumacast/releases/latest/download/latest-lite.json
```

端点与 `tauri.full.conf.json` / `tauri.conf.json` 保持一致；`src/contracts/config.ts`
与 `src-tauri/src/config.rs` 里的 `REPOSITORY_URL` 也指向同一个仓库。改仓库地址时
这四处要一起改，否则应用内「打开仓库」和 CI 生成的 `latest.json` 会指向不同地址。

## 本机验证更新流程

不必先发 Release。以 0.1.0 升级到 0.1.1 为例：

1. 把 `tauri.conf.json`（Lite）的 `plugins.updater.endpoints` 临时改为
   `["http://127.0.0.1:8800/latest-lite.json"]`，`tauri.full.conf.json`
   （完整版）改为 `["http://127.0.0.1:8800/latest.json"]`，版本保持 0.1.0。
2. 构建 0.1.0 并安装：

   ```powershell
   pnpm run build:app --all --latest-url-base http://127.0.0.1:8800
   ```

3. 把版本号提升到 0.1.1，用同一条命令再构建一次。`--latest-url-base`
   不能省略，否则清单会改回 GitHub 地址。
4. 用静态服务器暴露 `artifacts/`：
   `python -m http.server 8800 --directory artifacts`
5. 启动已安装的 0.1.0，检查更新 → 下载 → 安装，确认升级到 0.1.1。
6. 还原 `endpoints` 与版本号。

清单中的下载地址会指向 `http://127.0.0.1:8800/full/...` 与
`http://127.0.0.1:8800/lite/...`。

已有安装包、只想重写清单时，无需重新打包：

```powershell
pnpm run build:app --latest-only --all
pnpm run build:app --latest-only --all --latest-url-base http://127.0.0.1:8800
```

> [!NOTE]
> 更新包版本必须高于当前运行版本，否则 updater 判定为「已是最新」。

## 每次发版的许可证检查

1. 两个版本都应包含 `LICENSE`、`THIRD_PARTY_NOTICES.md`、`licenses/hls.js.txt`。
2. 完整版应包含 `mpv/` 下的 `LICENSE.GPL`、`LICENSE.LGPL`、`Copyright`。
3. Lite 版不应包含 `mpv/`。
4. 完整版 Release 说明必须给出与所分发 mpv 二进制对应的源码获取方式，或
   GPL 要求的书面源码获取承诺。
5. 第三方组件或打包资源变化时，同步更新 `docs/THIRD_PARTY_NOTICES.md`。
6. 当前安装包只有 updater 签名，没有 Windows Authenticode；有代码签名证书时
   应在 CI 增加签名步骤，否则需在 Release 说明 SmartScreen 提示。

## CI 自动发布

打 `v*` tag 时，`.github/workflows/ci.yml` 会完成签名、生成
`latest.json` / `latest-lite.json` 并附加到 GitHub Release，不需要手工上传：

1. 仓库 Settings → Secrets and variables → Actions 新增：
   - `TAURI_SIGNING_PRIVATE_KEY`：私钥**文件内容**（整段 base64，含换行）
   - `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`：私钥口令
2. Settings → Environments 新建 `release`，建议加 required reviewers；
   tag 保护也建议在分支保护规则里限制。
3. 修改版本号后推 tag：`git tag v0.1.1 && git push origin v0.1.1`

流水线在发版时依次执行：

| 步骤                    | 作用                                                                   |
| ----------------------- | ---------------------------------------------------------------------- |
| Check release metadata  | tag、四处版本号、发布说明和 updater endpoint 必须一致，失败在构建前    |
| Build installers        | 注入签名变量，按 tag 生成 `latest.json` / `latest-lite.json` 与 `.sig` |
| Check updater artifacts | 清单、产物、`.sig` 一一对应，且签名内容与清单一致                      |
| Verify signatures       | 用 `plugins.updater.pubkey` 对每个安装包做真实 minisign 校验           |
| Release job             | 单独 job 下载构建产物并发布；不接触签名私钥                            |

普通 `main` push 与 PR 只做不带签名的完整打包，不注入签名变量；只有 `v*` tag
才执行签名、清单校验和发布。Release job 使用 `release` environment，建议在
仓库设置里加 required reviewers 和 tag 保护。

`docs/release-notes/<tag>.md` 必须存在且非空；缺失会在构建前直接失败，避免
跑完整轮 Windows 构建后才发现 Release 描述为空。`prerelease` 会根据 tag 中
是否包含 `-` 自动设置，例如 `v0.1.1-rc.1` 不会被发布为稳定版。

本地可以复验同一套检查：

```powershell
python scripts/check_release.py --tag v0.1.0 --notes docs/release-notes/v0.1.0.md
python scripts/check_updater_artifacts.py
cd src-tauri
cargo run --quiet --example verify_updater -- ..\artifacts
```

`scripts/make_latest_json.py` 写入的 platform 键遵循 updater 的查找规则
（`{os}-{arch}-{installer}`，再回退 `{os}-{arch}`）：

```
windows-x86_64-nsis   → LumaCast_<ver>_x64-setup.exe
windows-x86_64-msi    → LumaCast_<ver>_x64_en-US.msi
windows-x86_64        → 同上 NSIS（回退键，避免 MSI 要求先退出应用）
```

macOS 发布必须让安装包文件名带架构标记（`x86_64`/`x64` 或
`aarch64`/`arm64`）；脚本不会把同一个 `.app.tar.gz` 同时填给两个架构键。

> [!NOTE]
> 来自 fork 的 PR 拿不到 secrets，所以 `pull_request` 事件只跑一次不带签名的
> 完整打包，验证 NSIS / MSI 能出包；签名与发布只在 tag 上执行。

## GitHub Pages 演示站

推送到 `main` 且前端检查通过后，CI 会把浏览器演示版发布到 GitHub Pages。
项目页地址为 `https://<owner>.github.io/<repo>/`，用户页
`https://<owner>.github.io/` 则直接发布在根路径。接收页位于其下的
`receiver/receiver.html`。仓库根目录或 `public/` 存在 `CNAME` 时，CI 会把
base path 设为 `/`，以适配自定义域名。

仓库首次启用时，在 Settings → Pages → Build and deployment 将 Source
设为 **GitHub Actions**。后续发布不需要手工操作，也不会被 PR 或 tag 构建覆盖。
