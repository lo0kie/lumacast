"""Shared helpers for the release/build scripts.

Every script needs the same few facts — where the repo is, what version it
claims, which GitHub repository it publishes to. Keeping one copy here means a
change to the layout or to the version source only has to be made once.
"""

from __future__ import annotations

import json
import os
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SRC_TAURI = ROOT / "src-tauri"
TAURI_CONFIG = SRC_TAURI / "tauri.conf.json"
FULL_TAURI_CONFIG = SRC_TAURI / "tauri.full.conf.json"
CARGO_MANIFEST = SRC_TAURI / "Cargo.toml"
PACKAGE_JSON = ROOT / "package.json"
CONFIG_RS = SRC_TAURI / "src" / "config.rs"
CONTRACTS_CONFIG = ROOT / "src" / "contracts" / "config.ts"

VERSION_PATTERN = re.compile(r'^version\s*=\s*"([^"]+)"', re.M)
TS_VERSION_PATTERN = re.compile(r"\bversion:\s*'([^']+)'")


def read_json(path: Path) -> dict:
    """Parse a JSON file, failing with a readable message when it is missing."""
    if not path.is_file():
        raise SystemExit(f"缺少文件：{path}")
    return json.loads(path.read_text(encoding="utf-8"))


def tauri_version(config: Path = TAURI_CONFIG) -> str:
    """Version declared in a tauri config file."""
    version = read_json(config).get("version")
    if not version:
        raise SystemExit(f"tauri.conf.json 缺少 version 字段：{config}")
    return str(version)


def cargo_version() -> str:
    """Version declared in src-tauri/Cargo.toml."""
    match = VERSION_PATTERN.search(CARGO_MANIFEST.read_text(encoding="utf-8"))
    if not match:
        raise SystemExit(f"Cargo.toml 缺少 version：{CARGO_MANIFEST}")
    return match.group(1)


def package_version() -> str | None:
    """Version declared in package.json, or None when absent."""
    version = read_json(PACKAGE_JSON).get("version")
    return str(version) if version else None


def contracts_version() -> str | None:
    """Version declared in src/contracts/config.ts (the frontend mirror)."""
    match = TS_VERSION_PATTERN.search(CONTRACTS_CONFIG.read_text(encoding="utf-8"))
    return match.group(1) if match else None


def updater_endpoints(config: Path = TAURI_CONFIG) -> list[str]:
    """Updater endpoint URLs declared in a tauri config file."""
    plugins = read_json(config).get("plugins") or {}
    updater = plugins.get("updater") or {}
    return [str(url) for url in updater.get("endpoints") or []]


def endpoint_errors(
    lite: list[str], full: list[str], *, lite_suffix: str, full_suffix: str
) -> list[str]:
    """Validate that each edition's updater endpoint points at its own manifest."""
    errors: list[str] = []
    if not any(url.endswith(lite_suffix) for url in lite):
        errors.append(f"Lite 的 updater endpoint 必须以 {lite_suffix} 结尾")
    if any(url.endswith(full_suffix) for url in lite):
        errors.append(f"Lite 的 updater endpoint 不能指向 {full_suffix}")
    if not any(url.endswith(full_suffix) for url in full):
        errors.append(f"完整版的 updater endpoint 必须以 {full_suffix} 结尾")
    return errors


def repository_slug() -> str | None:
    """`owner/name` for release URLs: CI env var first, then config.rs."""
    configured = os.environ.get("GITHUB_REPOSITORY", "").strip()
    if configured:
        return configured
    source = CONFIG_RS.read_text(encoding="utf-8")
    match = re.search(r'https://github\.com/([^/"\s]+/[^/"\s]+)', source)
    return match.group(1) if match else None


def report(errors: list[str]) -> int:
    """Print collected errors to stderr and return the conventional exit code."""
    for error in errors:
        print(f"error: {error}", file=sys.stderr)
    return 1 if errors else 0
