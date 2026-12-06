#!/usr/bin/env python3
"""Generate the updater manifest (latest.json) from a built bundle.

Tauri's updater fetches a single JSON file describing the newest release.
Writing it by hand is error-prone (one mismatched signature and every client
rejects the update), so CI generates it from the artifacts that were just built.

Usage:
    python scripts/make_latest_json.py --tag v0.1.1 --notes-file notes.md
    python scripts/make_latest_json.py --tag v0.1.1 --url-base http://127.0.0.1:8800
"""

from __future__ import annotations

import argparse
import json
import os
import sys
from datetime import datetime, timezone
from pathlib import Path
from urllib.parse import quote

from common import ROOT, repository_slug, tauri_version

BUNDLE = ROOT / "src-tauri" / "target" / "release" / "bundle"
OUTPUT = ROOT / "artifacts" / "latest.json"

# Tauri 的 platform key 决定客户端挑哪个包下载。
# 形如 `{os}-{arch}-{installer}`，installer 取自 updater crate 的 Installer::name()：
# Windows 上 nsis / msi，macOS 是 app，Linux 是 appimage / deb / rpm。
# 缺 installer 后缀的 `{os}-{arch}` 可作为回退键。
# 默认只生成当前平台；`LUMA_PLATFORMS=all` 或逗号分隔的键可覆盖。
PLATFORM_TARGETS = {
    "windows": [
        ("windows-x86_64-nsis", "nsis", "*-setup.exe"),
        ("windows-x86_64-msi", "msi", "*.msi"),
    ],
    "darwin": [
        # Tauri writes the architecture into the artifact name when both
        # architectures are published. Never pair both keys with a generic
        # archive: that would offer an x64 build to Apple Silicon users (or
        # vice versa).
        ("darwin-x86_64-app", "macos", ("*x86_64*.app.tar.gz", "*x64*.app.tar.gz")),
        ("darwin-aarch64-app", "macos", ("*aarch64*.app.tar.gz", "*arm64*.app.tar.gz")),
    ],
    "linux": [
        ("linux-x86_64-appimage", "appimage", "*.AppImage.tar.gz"),
        ("linux-x86_64-deb", "deb", "*.deb"),
    ],
}

PLATFORM_FALLBACK = {
    "windows-x86_64-nsis": "windows-x86_64",
    "darwin-x86_64-app": "darwin-x86_64",
    "darwin-aarch64-app": "darwin-aarch64",
    "linux-x86_64-appimage": "linux-x86_64",
}


def selected_targets() -> list[tuple[str, str, str | tuple[str, ...]]]:
    requested = os.environ.get("LUMA_PLATFORMS", "").strip()
    if requested == "all":
        return [target for group in PLATFORM_TARGETS.values() for target in group]

    all_targets = [target for group in PLATFORM_TARGETS.values() for target in group]
    if requested:
        keys = [item.strip() for item in requested.split(",") if item.strip()]
        selected = [target for target in all_targets if target[0] in keys]
        unknown = [key for key in keys if key not in {target[0] for target in all_targets}]
        if unknown:
            raise SystemExit(f"未知的 LUMA_PLATFORMS 目标：{', '.join(unknown)}")
        return selected

    platforms = [sys.platform]
    targets: list[tuple[str, str, str]] = []
    for platform in platforms:
        platform = platform.strip()
        if platform.startswith("win"):
            targets.extend(PLATFORM_TARGETS["windows"])
        elif platform.startswith("darwin"):
            targets.extend(PLATFORM_TARGETS["darwin"])
        elif platform.startswith("linux"):
            targets.extend(PLATFORM_TARGETS["linux"])
    return targets


def find_artifact(
    bundle: Path,
    directory: str,
    patterns: str | tuple[str, ...],
    prefix: str | None = None,
) -> Path | None:
    """Find an installer for one edition inside that edition's bundle directory."""
    candidates = (patterns,) if isinstance(patterns, str) else patterns
    for pattern in candidates:
        matches = sorted((bundle / directory).glob(pattern))
        if prefix:
            matches = [path for path in matches if path.name.startswith(prefix)]
        if matches:
            return matches[0]
    return None

def build_entry(
    artifact: Path, url_base: str | None, bundle: Path, tag: str
) -> dict[str, str]:
    if " " in artifact.name:
        raise SystemExit(
            f"安装包文件名包含空格：{artifact.name}\n"
            "GitHub 会把发布资产名中的空格改写为点号，直接生成的下载地址会 404。\n"
            "请使用 scripts/build.py 构建（会规范化为连字符），或先重命名文件。"
        )
    signature_path = artifact.with_suffix(artifact.suffix + ".sig")
    if not signature_path.is_file():
        raise SystemExit(
            f"缺少签名文件：{signature_path.name}\n"
            "请确认构建时设置了 TAURI_SIGNING_PRIVATE_KEY。"
        )
    relative = artifact.relative_to(bundle).as_posix()
    return {
        "signature": signature_path.read_text(encoding="utf-8").strip(),
        "url": (
            f"{url_base.rstrip('/')}/{quote(relative, safe='/')}"
            if url_base
            else release_url(artifact.name, tag)
        ),
    }


def release_url(name: str, tag: str) -> str:
    server = os.environ.get("GITHUB_SERVER_URL", "https://github.com").rstrip("/")
    repo = repository_slug()
    return f"{server}/{repo}/releases/download/{tag}/{quote(name, safe='')}"


def main() -> int:
    parser = argparse.ArgumentParser(description="Generate latest.json for the updater")
    parser.add_argument("--tag", required=True, help="release tag, e.g. v0.1.1")
    parser.add_argument("--notes-file", help="file containing release notes (markdown)")
    parser.add_argument(
        "--bundle",
        default=str(BUNDLE),
        help="bundle directory to read installers from",
    )
    parser.add_argument(
        "--output",
        default=str(OUTPUT),
        help="path of the generated updater manifest",
    )
    parser.add_argument(
        "--artifact-prefix",
        help="only accept installer filenames starting with this product prefix",
    )
    parser.add_argument(
        "--check-version",
        action="store_true",
        help="fail when the tag does not match tauri.conf.json",
    )
    parser.add_argument(
        "--url-base",
        help="serve artifacts from this base URL instead of GitHub Releases (local testing)",
    )
    args = parser.parse_args()

    version = tauri_version()
    tag_version = args.tag.removeprefix("v") if args.tag.startswith("v") else args.tag
    if args.check_version and tag_version != version:
        print(
            f"tag {args.tag} 与 tauri.conf.json 的版本 {version} 不一致",
            file=sys.stderr,
        )
        return 1

    bundle = Path(args.bundle)
    platforms: dict[str, dict[str, str]] = {}
    for key, directory, pattern in selected_targets():
        artifact = find_artifact(bundle, directory, pattern, args.artifact_prefix)
        if artifact is None:
            continue
        platforms[key] = build_entry(
            artifact,
            args.url_base.rstrip("/") if args.url_base else None,
            bundle,
            args.tag,
        )

    if not platforms:
        print(f"在 {bundle} 下找不到任何安装包", file=sys.stderr)
        return 1

    # 每个平台补一个无 installer 后缀的回退键；Windows 优先 NSIS，
    # 避免 MSI 要求先退出应用。
    for key, fallback in PLATFORM_FALLBACK.items():
        if key in platforms and fallback not in platforms:
            platforms[fallback] = platforms[key]

    notes = ""
    if args.notes_file:
        notes_path = Path(args.notes_file)
        if not notes_path.is_file():
            print(f"发布说明不存在：{notes_path}", file=sys.stderr)
            return 1
        notes = notes_path.read_text(encoding="utf-8").strip()

    manifest = {
        "version": version,
        "notes": notes,
        "pub_date": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "platforms": platforms,
    }

    output = Path(args.output)
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")

    print(f"wrote {output}")
    for key, entry in platforms.items():
        print(f"    {key}: {entry['url'].rsplit('/', 1)[-1]}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
