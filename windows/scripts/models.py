#!/usr/bin/env python3
"""Gets what screenshot-reader.exe needs to read text: two models of PaddleOCR, and the letters that they know.

    python3 -I windows/scripts/models.py <folder>

The program looks for them in the folder `Models` next to itself. Everything has a fixed version and a checksum, and
what is there already is not downloaded again.

    find.onnx      finds the lines in a picture
    read.onnx      reads one line, whatever language it is in
    letters.txt    what it can write, one letter in each line

PP-OCRv6 small by the PaddlePaddle authors, under the Apache License 2.0.
"""

from __future__ import annotations

import hashlib
import json
import sys
import time
import urllib.request
from http.client import HTTPException
from pathlib import Path

HUB = "https://huggingface.co/PaddlePaddle"
FINDING = f"{HUB}/PP-OCRv6_small_det_onnx/resolve/28fe5895c24fd108c19eb3e8479f4ab385fbfc62"
READING = f"{HUB}/PP-OCRv6_small_rec_onnx/resolve/b8f84f0b80c529de40b4fbb3544b84fa7233a513"

# The name of each file here, where it comes from, and its SHA-256.
MODELS = (
    ("find.onnx", f"{FINDING}/inference.onnx", "d73e0058b7a8086bbd57f3d10b8bcd4ff95363f67e06e2762b5e814fe9c9410e"),
    ("read.onnx", f"{READING}/inference.onnx", "5435fd747c9e0efe15a96d0b378d5bd157e9492ed8fd80edf08f30d02fa24634"),
)
# The letters are a part of the settings of the second one.
SETTINGS = (f"{READING}/inference.yml", "ab078671bb49f06228eadccd34f1bb501e157f7a047095ffb943ba81512c77d1")
COUNT = 18708
ATTEMPTS = 4


def download(url: str, wanted: str) -> bytes:
    """Only with the right checksum. Tries again when the connection breaks."""
    request = urllib.request.Request(url, headers={"User-Agent": "model-fetch"})
    for attempt in range(1, ATTEMPTS + 1):
        try:
            with urllib.request.urlopen(request, timeout=120) as answer:
                data = answer.read()
            break
        except (OSError, HTTPException) as error:
            if attempt == ATTEMPTS:
                sys.exit(f"failed: {url}: {error}")
            time.sleep(2**attempt)
    found = hashlib.sha256(data).hexdigest()
    if found != wanted:
        sys.exit(f"failed: {url}: the checksum is {found} instead of {wanted}")
    return data


def write(target: Path, data: bytes) -> None:
    """Nobody ever finds half of a file."""
    part = target.with_name(target.name + ".part")
    part.write_bytes(data)
    part.replace(target)
    print(f"{target.name}: {len(data) / 1e6:.1f} MB", flush=True)


def letters(settings: str) -> list[str]:
    """The list at the end of the settings, which are YAML: plain, in single or in double quotes."""
    result = []
    for line in settings.partition("character_dict:\n")[2].split("\n"):
        if not line.startswith("  - "):
            break
        text = line[4:]
        if text.startswith("'"):
            text = text[1:-1].replace("''", "'")
        elif text.startswith('"'):
            text = json.loads(text)
        result.append(text)
    return result


def has_letters(file: Path) -> bool:
    """Whether the list is there, and all of it."""
    lines = file.read_bytes().split(b"\n") if file.is_file() else []
    return len(lines) == COUNT + 1 and lines[-1] == b"" and all(lines[:-1])


def main() -> None:
    if len(sys.argv) != 2:
        sys.exit(f"usage: {Path(sys.argv[0]).name} <folder>")
    folder = Path(sys.argv[1])
    folder.mkdir(parents=True, exist_ok=True)
    for name, url, wanted in MODELS:
        target = folder / name
        if not target.is_file() or hashlib.sha256(target.read_bytes()).hexdigest() != wanted:
            write(target, download(url, wanted))
    target = folder / "letters.txt"
    if not has_letters(target):
        known = letters(download(*SETTINGS).decode("utf-8"))
        write(target, "".join(f"{letter}\n" for letter in known).encode("utf-8"))
        if not has_letters(target):
            target.unlink()
            sys.exit(f"failed: there are {len(known)} letters instead of {COUNT}")


if __name__ == "__main__":
    main()
