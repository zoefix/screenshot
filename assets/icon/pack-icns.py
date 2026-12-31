#!/usr/bin/env python3
"""Packs the pictures in an .icns file more tightly, without changing a pixel. The app carries two copies of its icon."""

from __future__ import annotations

import struct
import sys
import zlib
from collections.abc import Iterator
from pathlib import Path

SIGNATURE = b"\x89PNG\r\n\x1a\n"
PIXEL = 4
STRATEGIES = (zlib.Z_DEFAULT_STRATEGY, zlib.Z_FILTERED, zlib.Z_RLE)


def parts(data: bytes, start: int, *, length_first: bool) -> Iterator[tuple[bytes, bytes]]:
    """The parts of an .icns file, whose lengths include their headers, or of a PNG file, where the length comes first."""
    while start < len(data):
        if length_first:
            length, kind = struct.unpack_from(">I4s", data, start)
            yield kind, data[start + 8 : start + 8 + length]
            start += length + 12
        else:
            kind, length = struct.unpack_from(">4sI", data, start)
            if length < 8:
                sys.exit("error: This is not a valid .icns file.")
            yield kind, data[start + 8 : start + length]
            start += length


def guess(method: int, left: int, above: int, corner: int) -> int:
    """What a filter of PNG expects a byte to be."""
    if method == 4:
        estimate = left + above - corner
        return min((left, above, corner), key=lambda value: abs(estimate - value))
    return (0, left, above, (left + above) // 2)[method]


def unfiltered(data: bytes, width: int) -> list[bytes]:
    stride, rows, above = width * PIXEL, [], bytes(width * PIXEL)
    for start in range(0, len(data), stride + 1):
        method, row = data[start], bytearray(data[start + 1 : start + 1 + stride])
        for index in range(stride):
            left, corner = (row[index - PIXEL], above[index - PIXEL]) if index >= PIXEL else (0, 0)
            row[index] = (row[index] + guess(method, left, above[index], corner)) & 0xFF
        above = bytes(row)
        rows.append(above)
    return rows


def filtered(rows: list[bytes], method: int) -> bytes:
    result, above = bytearray(), bytes(len(rows[0]))
    for row in rows:
        result.append(method)
        for index, value in enumerate(row):
            left, corner = (row[index - PIXEL], above[index - PIXEL]) if index >= PIXEL else (0, 0)
            result.append((value - guess(method, left, above[index], corner)) & 0xFF)
        above = row
    return bytes(result)


def compressed(data: bytes, strategy: int) -> bytes:
    packer = zlib.compressobj(9, zlib.DEFLATED, 15, 9, strategy)
    return packer.compress(data) + packer.flush()


def packed(png: bytes) -> bytes:
    chunks = list(parts(png, len(SIGNATURE), length_first=True))
    header = next(data for kind, data in chunks if kind == b"IHDR")
    width, height, *form = struct.unpack(">IIBBBBB", header)
    if form != [8, 6, 0, 0, 0]:
        return png
    rows = unfiltered(zlib.decompress(b"".join(data for kind, data in chunks if kind == b"IDAT")), width)
    pixels = min((compressed(filtered(rows, method), strategy) for method in range(5) for strategy in STRATEGIES), key=len)
    if len(rows) != height or unfiltered(zlib.decompress(pixels), width) != rows:
        sys.exit("error: The picture would not be the same.")
    colors = [(kind, data) for kind, data in chunks if kind in (b"sRGB", b"iCCP", b"gAMA", b"cHRM")]
    result = SIGNATURE
    for kind, data in [(b"IHDR", header), *colors, (b"IDAT", pixels), (b"IEND", b"")]:
        result += struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    return min(png, result, key=len)


def main() -> None:
    if len(sys.argv) != 2:
        sys.exit(f"Usage: {Path(sys.argv[0]).name} <file.icns>")
    file = Path(sys.argv[1])
    data = file.read_bytes()
    if data[:4] != b"icns":
        sys.exit("error: This is not an .icns file.")
    body = b""
    for kind, picture in parts(data, 8, length_first=False):
        if picture.startswith(SIGNATURE):
            picture = packed(picture)
        body += kind + struct.pack(">I", len(picture) + 8) + picture
    file.write_bytes(b"icns" + struct.pack(">I", len(body) + 8) + body)
    print(f"{file.name}: {len(data)} bytes, now {len(body) + 8}")


if __name__ == "__main__":
    main()
