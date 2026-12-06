# Contributing to LumaCast

Thanks for your interest in improving LumaCast.

LumaCast is currently developed around a small, strict core: the Tauri/Rust backend owns DLNA, playback adapters, plugin lifecycle, and persistence; the React frontend owns presentation only. Please keep new code inside those boundaries.

## Before you start

- Read `README.md`, `docs/ARCHITECTURE.md`, `docs/PLUGINS.md`, and `docs/CONFIGURATION.md`.
- Check existing issues and pull requests before opening a duplicate.
- For large changes, open an issue first so the scope and design can be agreed before implementation.
- Security issues must not be filed as public issues. See `SECURITY.md`.

## Development setup

Required tools:

- Windows 11 x64 (current release target)
- Node.js 22+
- pnpm 10+
- Rust stable 1.85+
- Python 3.12+ for scripts under `scripts/`
- 7-Zip or Windows `tar` for full-edition mpv extraction

```powershell
pnpm install
git config core.hooksPath .githooks
pnpm run verify
pnpm run tauri:dev
```

`pnpm run dev` starts browser-only UI development with mock IPC and localStorage. It does not start the DLNA renderer.

## Project conventions

- Keep architecture boundaries clean. Run `pnpm run check:architecture`.
- Do not add IDE-only shims. The CLI checks are authoritative.
- Prefer standard-library or framework-owned solutions over custom state machines.
- Use `apply_patch` or normal editor writes; do not hand-edit generated files under `src-tauri/gen/`, `dist/`, or `artifacts/`.
- Frontend strings belong in `src/i18n/locales/zh-CN.json`; translation keys are derived from that file.
- Backend/frontend contract changes must be reflected in `src/contracts/` and checked by `pnpm run check:architecture`.
- Plugin protocol changes require a version decision and updates to `docs/PLUGINS.md`.

## Branches and commits

- Use short, descriptive branch names, for example `fix/dlna-speed`, `feat/plugin-import`.
- Keep commits focused. One logical change per commit is preferred.
- Commit messages should explain why the change exists, not only what changed.
- Do not commit signing keys, generated bundles, `mpv.exe`, logs, or local environment files.

## Pull request checklist

Before requesting review, make sure:

- [ ] `pnpm run verify` passes, or explain which step could not run locally.
- [ ] `pnpm run check:architecture` passes.
- [ ] Rust formatting, clippy, and tests pass.
- [ ] User-visible changes are documented in the relevant doc or release note.
- [ ] Plugin/protocol/contract changes keep backward compatibility or include a migration note.
- [ ] New dependencies are necessary and license-compatible; update `docs/THIRD_PARTY_NOTICES.md` when needed.
- [ ] Screenshots or logs are included for UI/network behavior changes when useful.

## Reporting bugs

Use the bug report template and include:

- LumaCast edition and version
- Windows version and player/device involved
- Steps to reproduce
- Expected and actual behavior
- Relevant logs from the settings page export

Please remove private LAN addresses, tokens, and personal media names from pasted logs.

## License

By contributing, you agree that your contribution is licensed under the MIT License.
