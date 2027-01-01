#!/usr/bin/env python3
"""Collects the notices of everything by other people that is part of the app for Windows, as their licenses demand.

The rules are those of the app for macOS: only what is linked counts, and an unknown license or a missing notice is an
error. The settings window brings .NET and the Windows App Runtime along, whose notices are in the NuGet packages that it
was built from.
"""

from __future__ import annotations

import argparse
import importlib.util
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SPEC = importlib.util.spec_from_file_location("licenses_of_macos", ROOT / "macos/scripts/licenses.py")
common = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(common)

TARGETS = ("x86_64-pc-windows-msvc", "aarch64-pc-windows-msvc")
# The programs, and the libraries of the one with the windows.
PARTS = (
    (ROOT / "windows", (
        "screenshot", "screenshot-encoder", "screenshot-reader", "screenshot-recorder", "screenshot-updater", "screenshot-bridge",
    )),
    (ROOT / "core", ("screenshot-ffi", "screenshot-assistants")),
)
MICROSOFT = "Microsoft Software License Terms"
# What is copied or compiled into the settings window, by the beginning and the end of the name of its package: title, license,
# page, what the package does not say itself, and its files with the terms and the notices.
PACKAGES = (
    ("runtime.win-", ".microsoft.dotnet.ilcompiler", ".NET", "MIT", "https://github.com/dotnet/runtime",
     f"Copyright (c) .NET Foundation and Contributors\n\n{common.MIT}", ("THIRD-PARTY-NOTICES.TXT",)),
    ("microsoft.windowsappsdk.base", "", "Windows App SDK", MICROSOFT, "https://github.com/microsoft/WindowsAppSDK",
     "", ("license.txt", "NOTICE.txt")),
    ("microsoft.windowsappsdk.winui", "", "WinUI", MICROSOFT, "https://github.com/microsoft/microsoft-ui-xaml",
     "", ("license.txt", "NOTICE.txt")),
    ("microsoft.web.webview2", "", "WebView2", "BSD-3-Clause", "https://developer.microsoft.com/microsoft-edge/webview2",
     "", ("LICENSE.txt", "NOTICE.txt")),
)


def rust() -> dict[tuple[str, str], dict]:
    found = {}
    for folder, names in PARTS:
        common.CORE, common.TARGETS = folder, TARGETS
        common.PACKAGES = tuple(part for name in names for part in ("--package", name))
        found |= {(package["name"], package["version"]): package for package in common.packages()}
    return found


def file(folder: Path, name: str) -> Path | None:
    """Whatever the case of its letters is."""
    return next((path for path in folder.iterdir() if path.name.lower() == name.lower()), None)


def nuget(folder: Path) -> list[tuple[str, str, str, str]]:
    parts = []
    for start, end, title, license_name, page, own, names in PACKAGES:
        packages = [path for path in folder.iterdir() if path.name.startswith(start) and path.name.endswith(end)]
        versions = sorted(path for package in packages for path in package.iterdir() if path.is_dir())
        if not versions:
            raise common.Missing(f"there is no package {start}…{end} in {folder}")
        files = [file(versions[-1], name) for name in names]
        if None in files:
            raise common.Missing(f"{versions[-1]} has no {names[files.index(None)]}")
        texts = [own, *(path.read_text(encoding="utf-8-sig", errors="replace").strip() for path in files)]
        notice = "\n\n".join(text for text in texts if text)
        parts.append((f"{title} {versions[-1].name}", license_name, page, notice.replace("\r\n", "\n")))
    return parts


def collect(packages: Path | None) -> str:
    parts = []
    for (name, version), package in sorted(rust().items()):
        license_name = common.license_of(package)
        page = package["repository"] or package["homepage"] or "https://crates.io/crates/" + name
        parts.append((f"{name} {version}", license_name, page, common.notice_of(package, license_name)))
    title, license_name, page, owner = common.STANDARD_LIBRARY
    parts.append((title, license_name, page, f"{owner}\n\n{common.MIT}"))
    terms = (ROOT / "core/screenshot-translate/data/LICENSE").read_text(encoding="utf-8").strip()
    page = "https://github.com/PaddlePaddle/PaddleOCR"
    parts.append(("PP-OCRv6 small and PP-OCRv5 Korean", "Apache-2.0", page, f"Copyright (c) 2025 PaddlePaddle Authors\n\n{terms}"))
    parts += nuget(packages) if packages else []
    line = "=" * 80
    head = "Screenshot contains the following software by other people. Many thanks to everybody who has worked on it."
    texts = [
        f"{line}\n{title}\n{name} – {page}\n{line}\n\n{common.without_terms(notice)}" for title, name, page, notice in parts
    ]
    return "\n\n".join([head, *texts, f"{line}\nThe MIT License\n{line}\n\n{common.MIT}"]) + "\n"


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--nuget", type=Path, help="the folder with the NuGet packages that the settings were built from")
    parser.add_argument("--output", type=Path, help="where to write the notices; without it they are only checked")
    options = parser.parse_args()
    try:
        text = collect(options.nuget)
    except (common.Missing, OSError, ValueError) as error:
        print(f"licenses.py: {error}", file=sys.stderr)
        return 1
    if options.output:
        # Windows programs expect these ends of lines.
        options.output.write_bytes(text.replace("\n", "\r\n").encode())
    print(f"{text.count('=' * 80) // 2 - 1} parts by other people, {len(text.encode()) // 1000} KB of notices")
    return 0


if __name__ == "__main__":
    sys.exit(main())
