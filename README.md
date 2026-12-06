# LumaCast

LumaCast is a lightweight desktop DLNA/UPnP Media Renderer (DMR). A phone video app on the same LAN discovers it and casts media to it; you then choose whether to play the stream in a local player or in the browser. Two editions are available: the full edition bundles [mpv](https://mpv.io/), while the Lite edition does not include mpv and lets users install it themselves or connect it through a player plugin. The app stays in the system tray and provides device status, cast targeting, and themed settings; playback itself is fully delegated to the selected player.

[简体中文](README.zh-CN.md)

Windows 11 x64 is currently the only fully supported target. Platform-specific behavior is concentrated in `src-tauri/src/platform.rs` (executable discovery, console behavior, mpv IPC endpoint, system open, plugin scripts, file-picker filters, interface naming, SSDP sockets, and tray clicks) and in `TITLEBAR_POLICY` in `src/config/desktop.ts`. macOS and Linux title-bar policies and branches are reserved, but internal-player support is not enabled there yet to avoid shipping an unverified half-feature.

## Features

- SSDP discovery with standard M-SEARCH and alive/byebye announcements.
- AVTransport, RenderingControl, and ConnectionManager UPnP services for common phone casting apps.
- The full edition includes mpv with no separate installation. In the Lite edition, add a player plugin, enter the mpv executable path, and select "mpv (built-in protocol)". mpv (JSON IPC) and VLC (HTTP interface) support play, pause, stop, seeking, volume, mute, and playback speed. PotPlayer, MPC, and generic executables use launch-only playback.
- Optional relay mode: a local HTTP endpoint forwards the current cast to the player, handling `file://` paths and range requests. HLS streams remain direct.
- On the first cast, or whenever there is no active target, a separate Tauri "Select Player" window opens. Once chosen, later videos for the same target are reused without asking again and without automatically relaunching a player.
- Complete device description, SCPD, SOAP, and GENA `LastChange` events.
- Browser receiver: open `/receiver` on the LAN to play and control the current cast with an HTML5 video player. HLS (`.m3u8`) is supported, progress is reported back to the desktop app, and local files and remote direct links are automatically relayed to the browser. The receiver is reopened automatically on the next cast after it is closed.
- Plugin system: subscribe to playback, volume, and device events through `plugin.json`, or declare players under `players` with their own process or built-in `mpv_ipc`, `vlc_http`, and `launch` transports. Plugins run in separate processes and are disabled by default.
- The Plugins page provides built-in forms for adding and editing plugins and player declarations, so manifests do not need to be written by hand.
- Tauri 2 desktop shell with a tray icon, start on login, and start minimized.
- React 19 and strict TypeScript frontend with DDD layering and ESLint boundary checks.
- CSS-variable theming: light/dark mode, five accent colors, three density levels, and font/UI scaling.
- Simplified Chinese UI powered by react-i18next with typed resource keys; Chinese and follow-system language modes are supported.
- A unified SQLite storage adapter, with a localStorage fallback for browser development.
- Unified frontend and backend logging: detailed diagnostics in development; lifecycle, failures, and necessary troubleshooting information in production.

## Requirements

- Windows 11 x64 (WebView2 is normally installed with the OS)
- Node.js 22+
- pnpm 10+
- Rust stable 1.85+
- Python 3.12+ (only for scripts under `scripts/`)
- 7-Zip or the built-in Windows `tar` (to extract the mpv archive during full builds)
- The full edition does not require a separate mpv installation. For the Lite edition, install mpv yourself, add a player plugin on the Plugins page, and enter its executable path. You can also use VLC 3+ for full playback control, or PotPlayer, MPC-HC/BE, or any executable for launch-only playback. The executable may be on `PATH` or specified as an absolute path.

`mpv.exe` is about 117 MiB and is not committed to Git. The first full build downloads and extracts it using a pinned hash. For offline builds, run `python scripts/fetch_mpv.py` first.

## Quick start

```powershell
pnpm install
pnpm run verify
pnpm run tauri:dev
```

The repository includes a pre-commit validation hook. Enable it once after cloning; then every `git commit` runs `scripts/verify.py` first:

```powershell
git config core.hooksPath .githooks
```

On the first launch, LumaCast generates a device UDN and starts the DLNA service on port `38080`. When Windows Firewall prompts, allow access on private networks. Then select LumaCast in your phone app's "Cast/TV" list and choose the player in the desktop "Select Player" window. Later videos reuse the selected target.

For UI-only debugging, browser mode uses a mock player and localStorage without starting the real DLNA service:

```powershell
pnpm run dev
```

## Common commands

| Command                            | Description                                                                    |
| ---------------------------------- | ------------------------------------------------------------------------------ |
| `pnpm run dev`                     | Vite browser development mode                                                  |
| `pnpm run tauri:dev`               | Tauri desktop development mode                                                 |
| `pnpm run build`                   | Build the frontend to `dist/` (static checks are handled by `check:parallel`)  |
| `pnpm run tauri:build`             | Build the full desktop installer                                               |
| `pnpm run build:app`               | Build the full edition and copy it to `artifacts/`                             |
| `pnpm run build:app --lite`        | Build the Lite edition and copy it to `artifacts/`                             |
| `pnpm run build:app --all`         | Build both editions in sequence                                                |
| `pnpm run verify`                  | Formatting, lint, types, tests, build, and Rust checks                         |
| `pnpm run verify:fast`             | Same as above, skipping the frontend build                                     |
| `pnpm run verify:rust`             | Rust checks only                                                               |
| `pnpm run check:parallel`          | Run architecture/format/lint/type/test checks in parallel, stopping on failure |
| `pnpm run check:architecture`      | Check layer boundaries, command contracts, and cross-language contracts        |
| `pnpm run check:contracts`         | Check cross-language contracts only                                            |
| `pnpm run format` / `format:check` | Prettier write / check                                                         |
| `pnpm run lint` / `lint:fix`       | ESLint check / fix                                                             |
| `pnpm run test` / `test:watch`     | Vitest once / watch                                                            |
| `pnpm run icons`                   | Derive all icon sizes from `src/assets/brand/app-icon.svg`                     |

## Documentation

- [Architecture and layering](docs/ARCHITECTURE.md)
- [Extension guide](docs/EXTENDING.md)
- [Configuration and networking](docs/CONFIGURATION.md)
- [Theming and design variables](docs/THEMING.md)
- [Plugin development and event protocol](docs/PLUGINS.md)
- [Third-party components and licenses](docs/THIRD_PARTY_NOTICES.md)
- [Troubleshooting](docs/TROUBLESHOOTING.md)
- [FAQ](docs/FAQ.md)
- [Roadmap](docs/ROADMAP.md)
- [Contributing](CONTRIBUTING.md)
- [Security policy](SECURITY.md)
- [Code of conduct](CODE_OF_CONDUCT.md)
- [Governance](GOVERNANCE.md)
- [Changelog](CHANGELOG.md)

## License

[MIT](LICENSE). See [docs/THIRD_PARTY_NOTICES.md](docs/THIRD_PARTY_NOTICES.md) for bundled third-party components and licenses.
