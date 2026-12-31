#!/usr/bin/env python3
"""Collects the notices of all open source software that is part of the app, as their licenses demand.

Only what is linked into the core counts: no build scripts, no macros, nothing that only tests use. Fails when a
license is not one of those that go together with the MIT license of this project, or when a notice is missing.
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CORE = ROOT / "core"
TARGETS = ("aarch64-apple-darwin", "x86_64-apple-darwin")
# What the app has of the core: the library, and the program that asks the assistants.
PACKAGES = ("--package", "screenshot-ffi", "--package", "screenshot-assistants")
# The first one that a package offers is the one it is used under.
KNOWN = ("MIT", "Zlib", "BSD-3-Clause", "BSD-2-Clause", "ISC", "Apache-2.0", "MPL-2.0")
# Notices that packages have in other places, by the name of the package.
PARTS = {"libwebp-sys": ("vendor/COPYING", "vendor/PATENTS")}
# Data that is part of the core without being a package: its name, its license, its page and the file with the notice.
DATA = (("The dictionaries of OpenCC", "Apache-2.0", "https://github.com/BYVoid/OpenCC", "core/screenshot-translate/data/LICENSE"),)
STANDARD_LIBRARY = ("The Rust standard library", "MIT", "https://github.com/rust-lang/rust", "Copyright (c) The Rust Project Contributors")

MIT = """Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the Software without restriction, including without limitation the
rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit
persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the
Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE
WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR
COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR
OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE."""
MPL = """This part is subject to the terms of the Mozilla Public License, v. 2.0, which can be read at
https://mozilla.org/MPL/2.0/. It is used without any changes, and its source code is available at the address above."""


class Missing(Exception):
    pass


def cargo(*arguments: str) -> str:
    result = subprocess.run(("cargo", *arguments), cwd=CORE, capture_output=True, text=True)
    if result.returncode != 0:
        raise Missing(result.stderr.strip() or "cargo failed")
    return result.stdout


def packages() -> list[dict]:
    """Everything that is linked into these for any kind of Mac."""
    linked = set()
    for target in TARGETS:
        tree = cargo("tree", "--locked", *PACKAGES, "--edges", "normal,no-proc-macro", "--target", target, "--prefix", "none",
                     "--format", "{p}")
        linked |= {tuple(line.split()[:2]) for line in tree.splitlines() if line.strip()}
    known = json.loads(cargo("metadata", "--locked", "--format-version", "1"))["packages"]
    found = [package for package in known if package["source"] and (package["name"], "v" + package["version"]) in linked]
    return sorted(found, key=lambda package: package["name"])


def license_of(package: dict) -> str:
    expression = package["license"] or ""
    offered = expression.replace("/", " OR ").replace("(", " ").replace(")", " ").split()
    for name in KNOWN:
        if name in offered:
            return name
    raise Missing(f'{package["name"]} has the license "{expression}", which nobody has looked at yet')


def notice_of(package: dict, name: str) -> str:
    folder = Path(package["manifest_path"]).parent
    texts = [(folder / part).read_text(encoding="utf-8") for part in PARTS.get(package["name"], ())]
    files = sorted(path for path in folder.iterdir() if path.name.upper().startswith(("LICENSE", "LICENCE", "COPYING")))
    own = [path for path in files if name.split("-")[0].upper() in path.name.upper()] or [
        path for path in files if path.stem.upper() in ("LICENSE", "LICENCE", "COPYING")]
    if own:
        texts.insert(0, own[0].read_text(encoding="utf-8"))
    elif name == "MPL-2.0":
        texts.insert(0, MPL)
    elif name == "MIT":
        authors = ", ".join(author.split("<")[0].strip() for author in package["authors"]) or "the authors of " + package["name"]
        texts.insert(0, f"Copyright (c) {authors}\n\n{MIT}")
    else:
        raise Missing(f'{package["name"]} comes without the text of its license, {name}')
    return "\n\n".join(text.strip().replace("\r\n", "\n") for text in texts)


def without_terms(notice: str) -> str:
    """The same words are in most notices. Whoever they are from is named in each of them, and the terms follow at the end once."""
    words = r"\s+".join(re.escape(word) for word in MIT.split())
    return re.sub(words, "The terms are those of the MIT License at the end.", notice)


def collect() -> str:
    parts = []
    for package in packages():
        name = license_of(package)
        page = package["repository"] or package["homepage"] or "https://crates.io/crates/" + package["name"]
        parts.append((f'{package["name"]} {package["version"]}', name, page, notice_of(package, name)))
    for title, name, page, file in DATA:
        parts.append((title, name, page, (ROOT / file).read_text(encoding="utf-8").strip()))
    title, name, page, owner = STANDARD_LIBRARY
    parts.append((title, name, page, f"{owner}\n\n{MIT}"))
    line = "=" * 80
    head = "Screenshot contains the following open source software. Many thanks to everybody who has worked on it."
    texts = [f"{line}\n{title}\n{name} – {page}\n{line}\n\n{without_terms(notice)}" for title, name, page, notice in parts]
    return "\n\n".join([head, *texts, f"{line}\nThe MIT License\n{line}\n\n{MIT}"]) + "\n"


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--output", type=Path, help="where to write the notices; without it they are only checked")
    options = parser.parse_args()
    try:
        text = collect()
    except (Missing, OSError, ValueError) as error:
        print(f"licenses.py: {error}", file=sys.stderr)
        return 1
    if options.output:
        options.output.write_text(text, encoding="utf-8")
    print(f"{text.count('=' * 80) // 2 - 1} parts by other people, {len(text.encode()) // 1000} KB of notices")
    return 0


if __name__ == "__main__":
    sys.exit(main())
