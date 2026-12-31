#!/usr/bin/env python3
"""Makes the icons for Windows from those of the macOS app. Run it after they have changed; it needs rsvg-convert.

Screenshot.ico is the icon of the program. The one in the notification area has a single color, white on a dark taskbar
and black on a light one, like those of the system.
"""

from __future__ import annotations

import struct
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PICTURE = ROOT / "assets" / "icon" / "icon-1024.png"
FRAME = ROOT / "assets" / "icon" / "Screenshot.icon" / "Assets" / "frame.svg"
OUTPUT = ROOT / "windows" / "screenshot" / "resources"

PROGRAM_SIZES = (16, 20, 24, 32, 40, 48, 64, 256)
TRAY_SIZES = (16, 20, 24, 28, 32, 40, 48)


def icon(pictures: dict[int, bytes]) -> bytes:
    """An .ico file with one PNG for each size."""
    header, body = struct.pack("<HHH", 0, 1, len(pictures)), b""
    offset = len(header) + 16 * len(pictures)
    for size, picture in sorted(pictures.items()):
        side = size % 256
        header += struct.pack("<BBBBHHII", side, side, 0, 0, 1, 32, len(picture), offset + len(body))
        body += picture
    return header + body


def drawn(svg: Path, size: int) -> bytes:
    command = ["rsvg-convert", "--width", str(size), "--height", str(size), str(svg)]
    return subprocess.run(command, check=True, capture_output=True).stdout


def shrunk(picture: Path, size: int, folder: Path) -> bytes:
    target = folder / f"{size}.png"
    command = ["sips", "--resampleHeightWidth", str(size), str(size), str(picture), "--out", str(target)]
    subprocess.run(command, check=True, capture_output=True)
    return target.read_bytes()


def tray(color: str, folder: Path) -> bytes:
    """Only the frame and what is in it, as large as the icon allows, with lines that stay clear at 16 pixels."""
    lines = FRAME.read_text(encoding="utf-8")
    start, end = lines.index("<g "), lines.index("</g>") + len("</g>")
    frame = lines[start:end].replace("#FFFFFF", color).replace('stroke-width="60"', 'stroke-width="76"')
    middle = f'<rect x="372" y="412" width="280" height="200" rx="52" fill="{color}"/>'
    picture = folder / f"tray-{color[1:]}.svg"
    picture.write_text(
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="172 172 680 680">{frame}{middle}</svg>', encoding="utf-8"
    )
    return icon({size: drawn(picture, size) for size in TRAY_SIZES})


def main() -> int:
    OUTPUT.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as name:
        folder = Path(name)
        program = icon({size: shrunk(PICTURE, size, folder) for size in PROGRAM_SIZES})
        (OUTPUT / "Screenshot.ico").write_bytes(program)
        (OUTPUT / "TrayOnDark.ico").write_bytes(tray("#FFFFFF", folder))
        (OUTPUT / "TrayOnLight.ico").write_bytes(tray("#000000", folder))
    return 0


if __name__ == "__main__":
    sys.exit(main())
