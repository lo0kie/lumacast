#!/usr/bin/env python3
"""Check updater manifests against the artifacts and signatures on disk."""

from __future__ import annotations

import argparse
import base64
import binascii
from pathlib import Path
from urllib.parse import unquote, urlsplit

from common import ROOT, read_json, report, tauri_version

EDITIONS = {
    "full": ("latest.json", "LumaCast"),
    "lite": ("latest-lite.json", "LumaCast-Lite"),
}


def find_artifact(root: Path, filename: str) -> Path | None:
    matches = sorted(path for path in root.rglob(filename) if path.is_file())
    return matches[0] if len(matches) == 1 else None


def main() -> int:
    parser = argparse.ArgumentParser(description="Validate latest.json against built artifacts")
    parser.add_argument("--artifacts", default=str(ROOT / "artifacts"))
    args = parser.parse_args()

    root = Path(args.artifacts)
    expected_version = tauri_version()
    errors: list[str] = []

    for edition, (manifest_name, prefix) in EDITIONS.items():
        manifest_path = root / manifest_name
        if not manifest_path.is_file():
            errors.append(f"缺少清单：{manifest_path}")
            continue
        manifest = read_json(manifest_path)
        if manifest.get("version") != expected_version:
            errors.append(
                f"{manifest_name} 版本为 {manifest.get('version')!r}，"
                f"期望 {expected_version!r}"
            )
        platforms = manifest.get("platforms", {})
        if not platforms:
            errors.append(f"{manifest_name} 没有平台条目")
            continue

        for key, entry in platforms.items():
            url = entry.get("url", "")
            filename = unquote(urlsplit(url).path.rsplit("/", 1)[-1])
            if not filename.startswith(f"{prefix}_"):
                errors.append(f"{manifest_name}/{key} 文件名不属于 {edition} 版：{filename}")
                continue
            expected_version = manifest.get("version")
            if expected_version and f"_{expected_version}_" not in filename:
                errors.append(f"{manifest_name}/{key} 文件名版本不匹配：{filename}")
                continue
            if edition == "lite" and filename.startswith("LumaCast_"):
                errors.append(f"{manifest_name}/{key} 文件名不属于 lite 版：{filename}")
                continue
            artifact = find_artifact(root / edition, filename)
            if artifact is None:
                errors.append(f"{manifest_name}/{key} 找不到唯一产物：{filename}")
                continue
            signature_path = artifact.with_suffix(artifact.suffix + ".sig")
            if not signature_path.is_file():
                errors.append(f"{manifest_name}/{key} 缺少签名：{signature_path.name}")
                continue
            signature = signature_path.read_text(encoding="utf-8").strip()
            if signature != entry.get("signature", "").strip():
                errors.append(f"{manifest_name}/{key} 签名与 {signature_path.name} 不一致")
            try:
                decoded = base64.b64decode(signature, validate=True).decode("utf-8")
            except (binascii.Error, UnicodeDecodeError):
                decoded = ""
            if not decoded.startswith("untrusted comment: signature from tauri secret key"):
                errors.append(f"{manifest_name}/{key} 签名格式不正确")
            if artifact.stat().st_size == 0:
                errors.append(f"{manifest_name}/{key} 产物为空：{artifact}")

    if report(errors) != 0:
        return 1

    print("updater artifacts ok")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
