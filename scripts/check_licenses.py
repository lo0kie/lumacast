#!/usr/bin/env python3
"""Check that declared npm dependencies use accepted licenses."""

from __future__ import annotations

import json
import re
import sys
from pathlib import Path

from common import ROOT, report

PACKAGE_JSON = ROOT / "package.json"
ALLOWED = {
    "MIT",
    "ISC",
    "Unlicense",
    "Apache-2.0",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "0BSD",
    "CC0-1.0",
}


def accepted(license_text: str) -> bool:
    expression = license_text.replace("(", " ").replace(")", " ")
    tokens = set(re.split(r"\s+", expression))
    return bool(tokens & ALLOWED) and "GPL" not in license_text.upper()


def main() -> int:
    package = json.loads(PACKAGE_JSON.read_text(encoding="utf-8"))
    dependencies = {**package.get("dependencies", {}), **package.get("devDependencies", {})}
    errors: list[str] = []
    for name in sorted(dependencies):
        manifest = ROOT / "node_modules" / name / "package.json"
        if not manifest.is_file():
            errors.append(f"missing installed manifest: {name}")
            continue
        data = json.loads(manifest.read_text(encoding="utf-8"))
        license_text = data.get("license") or json.dumps(data.get("licenses", []))
        if not accepted(str(license_text)):
            errors.append(f"unaccepted license for {name}: {license_text}")
    return report(errors)


if __name__ == "__main__":
    sys.exit(main())
