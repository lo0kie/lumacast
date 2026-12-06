#!/usr/bin/env python3
"""Fail early when release metadata and notes are inconsistent."""

from __future__ import annotations

import argparse
import re
from pathlib import Path

from common import (
    FULL_TAURI_CONFIG,
    PACKAGE_JSON,
    TAURI_CONFIG,
    cargo_version,
    contracts_version,
    endpoint_errors,
    package_version,
    report,
    tauri_version,
    updater_endpoints,
)


def main() -> int:
    parser = argparse.ArgumentParser(description="Check release tag, versions, notes and endpoints")
    parser.add_argument("--tag", required=True, help="git tag, e.g. v0.1.1")
    parser.add_argument("--notes", help="release notes markdown file")
    args = parser.parse_args()

    errors: list[str] = []
    tag_version = args.tag[1:] if args.tag.startswith("v") else args.tag
    if not re.fullmatch(r"\d+\.\d+\.\d+(?:[-+][0-9A-Za-z.-]+)?", tag_version):
        errors.append(f"tag 不是合法的 semver：{args.tag}")

    versions = {
        PACKAGE_JSON.name: package_version(),
        "src/contracts/config.ts": contracts_version(),
        "src-tauri/Cargo.toml": cargo_version(),
        "src-tauri/tauri.conf.json": tauri_version(),
        "tag": tag_version,
    }
    for label, value in versions.items():
        if value != tag_version:
            errors.append(f"{label} 版本为 {value!r}，期望 {tag_version!r}")

    errors.extend(
        endpoint_errors(
            updater_endpoints(TAURI_CONFIG),
            updater_endpoints(FULL_TAURI_CONFIG),
            lite_suffix="/latest-lite.json",
            full_suffix="/latest.json",
        )
    )

    if args.notes:
        notes = Path(args.notes)
        if not notes.is_file():
            errors.append(f"缺少发布说明：{notes}")
        elif not notes.read_text(encoding="utf-8").strip():
            errors.append(f"发布说明为空：{notes}")

    if report(errors) != 0:
        return 1

    print(f"release metadata ok: {args.tag}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
