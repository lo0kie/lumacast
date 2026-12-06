#!/usr/bin/env python3
"""Run every static check, test, and build for LumaCast."""

from __future__ import annotations

import argparse
import shutil
import subprocess
import sys
from pathlib import Path

from common import ROOT

TAURI = ROOT / "src-tauri"


def find_tool(name: str) -> str:
    binary = shutil.which(name)
    if binary is None:
        raise SystemExit(f"required tool not found on PATH: {name}")
    return binary


def run(name: str, command: list[str], cwd: Path = ROOT) -> bool:
    print(f"\n==> {name}")
    print("    " + " ".join(command))
    try:
        result = subprocess.run(command, cwd=cwd, check=False)
    except OSError as error:
        print(f"FAILED: {name}: {error}")
        return False
    if result.returncode != 0:
        print(f"FAILED: {name} (exit {result.returncode})")
        return False
    return True


def main() -> int:
    parser = argparse.ArgumentParser(description="Verify the LumaCast workspace")
    parser.add_argument("--skip-build", action="store_true", help="skip the frontend build")
    parser.add_argument("--skip-rust", action="store_true", help="skip Rust checks")
    parser.add_argument("--rust-only", action="store_true", help="run only Rust checks")
    args = parser.parse_args()

    pnpm = None if args.rust_only else find_tool("pnpm")
    cargo = None if args.skip_rust else find_tool("cargo")
    steps: list[tuple[str, list[str], Path]] = []

    if pnpm is not None:
        # 五项前端静态检查互不依赖，交给 concurrently 并行跑，失败即停。
        steps.append(("frontend checks", [pnpm, "run", "check:parallel"], ROOT))
        steps.append(("license check", [pnpm, "run", "check:licenses"], ROOT))
        if not args.skip_build:
            steps.append(("frontend build", [pnpm, "run", "build"], ROOT))

    if cargo is not None:
        steps.extend(
            [
                ("rust formatting", [cargo, "fmt", "--check"], TAURI),
                ("rust lints", [cargo, "clippy", "--all-targets", "--", "-D", "warnings"], TAURI),
                ("rust tests", [cargo, "test", "--all-targets"], TAURI),
            ]
        )

    if not steps:
        print("nothing to do")
        return 0

    failed: list[str] = []
    for name, command, cwd in steps:
        if not run(name, command, cwd):
            failed.append(name)

    print("\n" + "=" * 60)
    if failed:
        print(f"verification failed ({len(failed)}):")
        for name in failed:
            print(f"  - {name}")
        return 1

    print(f"verification passed ({len(steps)} checks)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
