#!/usr/bin/env python3
"""Build one or both LumaCast desktop editions."""

from __future__ import annotations

import argparse
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

from common import ROOT, SRC_TAURI, FULL_TAURI_CONFIG, repository_slug, tauri_version

FULL_CONFIG = FULL_TAURI_CONFIG
LATEST_SCRIPT = ROOT / "scripts" / "make_latest_json.py"
FETCH_MPV_SCRIPT = ROOT / "scripts" / "fetch_mpv.py"
TARGET = SRC_TAURI / "target"
ARTIFACTS = ROOT / "artifacts"

EDITIONS = ("full", "lite")


def clean_profile(profile: str) -> None:
    """Remove outputs that must not leak between editions."""
    base = TARGET / profile
    for path in (base / "bundle", base / "mpv", base / "resources" / "mpv"):
        if path.exists():
            shutil.rmtree(path)


def tauri_command(pnpm: str, edition: str, debug: bool, unsigned: bool) -> list[str]:
    command = [pnpm, "exec", "tauri", "build"]
    if edition == "full":
        command.extend(["--config", str(FULL_CONFIG)])
    if debug:
        command.append("--debug")
    if unsigned:
        command.extend(
            [
                "--config",
                json.dumps({"bundle": {"createUpdaterArtifacts": False}}),
            ]
        )
    return command


def build_edition(pnpm: str, edition: str, debug: bool, unsigned: bool) -> bool:
    """Run one tauri build and copy its bundle into artifacts/<edition>."""
    profile = "debug" if debug else "release"
    bundle = TARGET / profile / "bundle"
    clean_profile(profile)

    environment = os.environ.copy()
    environment["LUMACAST_EDITION"] = edition
    environment["VITE_LUMACAST_EDITION"] = edition
    command = tauri_command(pnpm, edition, debug, unsigned)

    print(f"\n==> {edition} ({profile})")
    print("    " + " ".join(command))
    result = subprocess.run(command, cwd=ROOT, env=environment, check=False)
    if result.returncode != 0:
        print(f"{edition} build failed", file=sys.stderr)
        return False

    if not bundle.is_dir():
        print(f"bundle directory not found: {bundle}", file=sys.stderr)
        return False

    destination = ARTIFACTS / edition
    shutil.copytree(bundle, destination)
    normalize_artifact_names(destination)
    # 签名是否齐全由 check_updater_artifacts.py 统一校验；这里只做信息输出。
    signatures = sorted(destination.rglob("*.sig"))
    if signatures:
        print(f"{len(signatures)} updater signature(s):")
        for path in signatures:
            print(f"    {path.relative_to(destination)}")
    return True


def normalize_artifact_names(destination: Path) -> None:
    """Keep distribution filenames space-free.

    GitHub rewrites spaces in release asset names to dots, so a manifest built
    from the original names would point at a 404. Normalizing here makes local
    and GitHub download URLs identical.
    """
    for path in sorted(destination.rglob("*")):
        if path.is_file() and " " in path.name:
            path.rename(path.with_name(path.name.replace(" ", "-")))


def ensure_mpv() -> bool:
    """Fetch the pinned mpv build before packaging the full edition."""
    print("\n==> bundled mpv")
    result = subprocess.run(
        [sys.executable, str(FETCH_MPV_SCRIPT)],
        cwd=ROOT,
        check=False,
    )
    return result.returncode == 0


def generate_latest(
    edition: str,
    tag: str,
    url_base: str | None,
    notes_file: str | None,
) -> bool:
    """Generate the updater manifest next to the installers."""
    output = ARTIFACTS / ("latest.json" if edition == "full" else "latest-lite.json")
    command = [
        sys.executable,
        str(LATEST_SCRIPT),
        "--tag",
        tag,
        "--check-version",
        "--bundle",
        str(ARTIFACTS / edition),
        "--artifact-prefix",
        "LumaCast-Lite" if edition == "lite" else "LumaCast",
        "--output",
        str(output),
    ]
    if url_base:
        command.extend(["--url-base", f"{url_base.rstrip('/')}/{edition}"])
    if notes_file:
        command.extend(["--notes-file", notes_file])

    environment = os.environ.copy()
    repository = repository_slug()
    if repository:
        environment["GITHUB_REPOSITORY"] = repository
    elif not url_base:
        print(
            "无法推断 GitHub 仓库地址；设置 GITHUB_REPOSITORY 或使用 --latest-url-base",
            file=sys.stderr,
        )
        return False

    print(f"\n==> updater manifest: {output.name}")
    result = subprocess.run(command, cwd=ROOT, env=environment, check=False)
    return result.returncode == 0


def main() -> int:
    parser = argparse.ArgumentParser(description="Build LumaCast installers")
    parser.add_argument("--debug", action="store_true", help="build the debug bundle")
    parser.add_argument(
        "--unsigned",
        action="store_true",
        help="allow building without updater signing keys (local testing only)",
    )
    parser.add_argument(
        "--tag",
        help="release tag for latest.json; defaults to v<version>",
    )
    parser.add_argument(
        "--latest-url-base",
        help="serve artifacts from this base URL in local updater manifests",
    )
    parser.add_argument(
        "--notes-file",
        help="release notes included in latest.json",
    )
    parser.add_argument(
        "--skip-latest",
        action="store_true",
        help="do not generate latest.json / latest-lite.json",
    )
    parser.add_argument(
        "--latest-only",
        action="store_true",
        help="only regenerate updater manifests from existing artifacts",
    )
    edition = parser.add_mutually_exclusive_group()
    edition.add_argument("--lite", action="store_true", help="build only LumaCast Lite")
    edition.add_argument("--all", action="store_true", help="build full and lite editions")
    args = parser.parse_args()

    selected = EDITIONS if args.all else (("lite",) if args.lite else ("full",))

    if args.latest_only:
        tag = args.tag or f"v{tauri_version()}"
        for name in selected:
            destination = ARTIFACTS / name
            if not destination.is_dir():
                print(
                    f"找不到 {destination}；先完整构建，或检查 --lite / --all。",
                    file=sys.stderr,
                )
                return 1
            normalize_artifact_names(destination)
            if not generate_latest(name, tag, args.latest_url_base, args.notes_file):
                return 1
        print("\nupdater manifests regenerated")
        return 0

    pnpm = shutil.which("pnpm")
    if pnpm is None:
        print("required tool not found on PATH: pnpm", file=sys.stderr)
        return 1

    if "full" in selected and not ensure_mpv():
        return 1

    if ARTIFACTS.exists():
        shutil.rmtree(ARTIFACTS)
    ARTIFACTS.mkdir(parents=True)

    for name in selected:
        if not build_edition(pnpm, name, args.debug, args.unsigned):
            return 1

    if not args.skip_latest:
        if args.unsigned:
            print("\nunsigned build: skipping updater manifests")
        elif args.debug:
            print("\ndebug build: skipping updater manifests")
        else:
            tag = args.tag or f"v{tauri_version()}"
            for name in selected:
                if not generate_latest(name, tag, args.latest_url_base, args.notes_file):
                    return 1

    destination = ARTIFACTS / selected[0] if len(selected) == 1 else ARTIFACTS
    print(f"\ninstallers copied to {destination}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
