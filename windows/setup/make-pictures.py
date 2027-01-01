#!/usr/bin/env python3
"""Makes the pictures of the installer from the icon of the app. Run it after that has changed; it needs rsvg-convert.

The large ones are on the left of the first and the last page, the small ones in the corner of those in between. The number
in a name is the scaling of Windows in percent. Everything around the icon is transparent, so that they fit light and dark
windows.
"""

from __future__ import annotations

import base64
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
ICON = ROOT / "assets" / "icon" / "icon-1024.png"
OUTPUT = Path(__file__).resolve().parent / "pictures"

# What Inno Setup asks for. Others are scaled, which makes them blurry.
LARGE = {100: (202, 386), 125: (269, 515), 150: (336, 643), 175: (403, 772), 200: (430, 824), 250: (534, 1022)}
SMALL = {100: 58, 125: 77, 150: 97, 175: 116, 200: 124, 250: 159}

GLOW = """<filter id="glow" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="13"/></filter>"""


def drawn(size: tuple[int, int], view: str, content: str) -> bytes:
    picture = base64.b64encode(ICON.read_bytes()).decode("ascii")
    svg = (
        f'<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="{view}">'
        f'<defs>{GLOW}<image id="icon" width="104" height="104" xlink:href="data:image/png;base64,{picture}"/></defs>'
        f"{content}</svg>"
    )
    command = ["rsvg-convert", "--unlimited", "--width", str(size[0]), "--height", str(size[1])]
    return subprocess.run(command, input=svg.encode("utf-8"), check=True, capture_output=True).stdout


def main() -> int:
    OUTPUT.mkdir(parents=True, exist_ok=True)
    # The icon lights up what is below it.
    glowing = (
        '<use xlink:href="#icon" x="49" y="141" opacity="0.55" filter="url(#glow)"/>'
        '<use xlink:href="#icon" x="49" y="127"/>'
    )
    for scale, size in LARGE.items():
        (OUTPUT / f"Large-{scale}.png").write_bytes(drawn(size, "0 0 202 386", glowing))
    for scale, side in SMALL.items():
        # As far from the edges as the text on the other side.
        icon = '<use xlink:href="#icon"/>'
        (OUTPUT / f"Small-{scale}.png").write_bytes(drawn((side, side), "-16 -16 136 136", icon))
    return 0


if __name__ == "__main__":
    sys.exit(main())
