#!/usr/bin/env python3
"""Fetch the pinned mpv build used by the full edition.

The extracted mpv.exe is about 117 MiB, which exceeds GitHub's 100 MiB
per-file limit, so it is intentionally not stored in Git. The compressed
upstream archive is pinned here; both its hash and the extracted executable
hash are verified before the file is installed.
"""

from __future__ import annotations

import argparse
import hashlib
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request
from pathlib import Path

from common import ROOT

DEST = ROOT / "src-tauri" / "resources" / "mpv" / "mpv.exe"
CACHE = ROOT / ".cache" / "mpv"

URL = (
    "https://github.com/shinchiro/mpv-winbuild-cmake/releases/download/"
    "20261204/mpv-x86_64-20261204-git-97f1d50712.7z"
)
ARCHIVE_NAME = URL.rsplit("/", 1)[-1]
ARCHIVE_SHA256 = "6C80424A11A5EFD1F08B2A444AF4111EEC2D480EE5EEF0992C2103D5058A9325"
EXE_SHA256 = "B4CA203685C0A1DEBF655F932AA0799D4B2872A073A98FC4BD6BDF6B99712A31"
DOWNLOAD_ATTEMPTS = 3


def digest(path: Path) -> str:
    value = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            value.update(chunk)
    return value.hexdigest().upper()


def download(archive: Path) -> None:
    """Download the pinned archive with a small exponential backoff.

    GitHub Releases occasionally returns 5xx or drops the connection; a single
    transient failure should not fail a 30-minute release build. Client errors
    (4xx) are permanent, so they are reported immediately.
    """
    partial = archive.with_suffix(archive.suffix + ".part")
    for attempt in range(1, DOWNLOAD_ATTEMPTS + 1):
        partial.unlink(missing_ok=True)
        try:
            request = urllib.request.Request(URL, headers={"User-Agent": "LumaCast build"})
            with urllib.request.urlopen(request, timeout=120) as response, partial.open(
                "wb"
            ) as output:
                shutil.copyfileobj(response, output, length=1024 * 1024)
            return
        except urllib.error.HTTPError as error:
            partial.unlink(missing_ok=True)
            if 400 <= error.code < 500:
                raise SystemExit(f"下载 mpv 失败：HTTP {error.code} {error.reason}") from error
            failure: Exception = error
        except (urllib.error.URLError, TimeoutError, OSError) as error:
            partial.unlink(missing_ok=True)
            failure = error

        if attempt == DOWNLOAD_ATTEMPTS:
            raise SystemExit(
                f"下载 mpv 失败（已尝试 {DOWNLOAD_ATTEMPTS} 次）：{failure}"
            ) from failure
        delay = 2**attempt
        print(
            f"下载失败（第 {attempt} 次）：{failure}；{delay}s 后重试",
            file=sys.stderr,
        )
        time.sleep(delay)


def archive_path(force: bool) -> Path:
    CACHE.mkdir(parents=True, exist_ok=True)
    archive = CACHE / ARCHIVE_NAME
    if not force and archive.is_file() and digest(archive) == ARCHIVE_SHA256:
        return archive

    archive.unlink(missing_ok=True)
    print(f"downloading {URL}")
    download(archive)

    partial = archive.with_suffix(archive.suffix + ".part")
    actual = digest(partial)
    if actual != ARCHIVE_SHA256:
        partial.unlink(missing_ok=True)
        raise SystemExit(f"mpv 压缩包校验失败：期望 {ARCHIVE_SHA256}，实际 {actual}")
    partial.replace(archive)
    return archive


def find_7z() -> str | None:
    for name in ("7z", "7za", "7zr"):
        binary = shutil.which(name)
        if binary:
            return binary
    for candidate in (
        Path(r"C:\Program Files\7-Zip\7z.exe"),
        Path(r"C:\Program Files (x86)\7-Zip\7z.exe"),
    ):
        if candidate.is_file():
            return str(candidate)
    return None


def extract(archive: Path) -> None:
    with tempfile.TemporaryDirectory(prefix="lumacast-mpv-") as temporary:
        directory = Path(temporary)
        seven = find_7z()
        if seven:
            command = [seven, "e", str(archive), f"-o{directory}", "mpv.exe", "-y"]
        else:
            tar = shutil.which("tar")
            if not tar:
                raise SystemExit(
                    "找不到 7-Zip 或 tar。请安装 7-Zip，或把 7z 加入 PATH 后重试。"
                )
            # Windows 自带的 bsdtar 可以直接读取 7z；作为没有 7-Zip 时的兜底。
            command = [tar, "-xf", str(archive), "-C", str(directory), "mpv.exe"]
        result = subprocess.run(command, capture_output=True, text=True, check=False)
        if result.returncode != 0:
            detail = (result.stderr or result.stdout).strip()
            raise SystemExit(f"解压 mpv 失败：{detail}")

        extracted = directory / "mpv.exe"
        if not extracted.is_file():
            raise SystemExit("压缩包中没有找到 mpv.exe")
        actual = digest(extracted)
        if actual != EXE_SHA256:
            raise SystemExit(f"mpv.exe 校验失败：期望 {EXE_SHA256}，实际 {actual}")

        DEST.parent.mkdir(parents=True, exist_ok=True)
        DEST.unlink(missing_ok=True)
        shutil.copy2(extracted, DEST)


def main() -> int:
    parser = argparse.ArgumentParser(description="Fetch the pinned mpv executable")
    parser.add_argument("--force", action="store_true", help="re-download and re-extract")
    parser.add_argument(
        "--check",
        action="store_true",
        help="only verify the existing executable; do not touch the network",
    )
    args = parser.parse_args()

    if args.check:
        if DEST.is_file() and digest(DEST) == EXE_SHA256:
            print(f"mpv.exe ready: {DEST}")
            return 0
        print(f"mpv.exe missing or mismatched: {DEST}", file=sys.stderr)
        return 1

    if not args.force and DEST.is_file() and digest(DEST) == EXE_SHA256:
        print(f"mpv.exe already up to date: {DEST}")
        return 0

    extract(archive_path(args.force))
    if digest(DEST) != EXE_SHA256:
        raise SystemExit(f"安装后的 mpv.exe 校验失败：{DEST}")
    print(f"mpv.exe ready: {DEST}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
