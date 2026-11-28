"""生成 Tauri Windows 构建所需的最小图标（纯标准库，无第三方依赖）。

运行: python scripts/gen_icons.py
输出: apps/desktop/src-tauri/icons/icon.ico / icon.png
"""
from __future__ import annotations

import struct
import zlib
from pathlib import Path

SIZE = 64
OUT = Path(__file__).resolve().parent.parent / "apps/desktop/src-tauri/icons"


def pixel(x: int, y: int) -> tuple[int, int, int, int]:
    """深蓝底 + 对角浅色笔画，形成一个简洁的 M 形标记。"""
    cx, cy = SIZE / 2, SIZE / 2
    r = ((x - cx) ** 2 + (y - cy) ** 2) ** 0.5
    if r > SIZE * 0.47:
        return (0, 0, 0, 0)
    if abs((x - cx) + (y - cy)) < 3 or abs((x - cx) - (y - cy)) < 3 or x < SIZE * 0.32:
        return (240, 200, 110, 255)
    return (38, 52, 82, 255)


def png_bytes() -> bytes:
    raw = bytearray()
    for y in range(SIZE):
        raw.append(0)
        for x in range(SIZE):
            raw.extend(pixel(x, y))
    def chunk(tag: bytes, data: bytes) -> bytes:
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data))
    ihdr = struct.pack(">IIBBBBB", SIZE, SIZE, 8, 6, 0, 0, 0)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr)
            + chunk(b"IDAT", zlib.compress(bytes(raw), 9)) + chunk(b"IEND", b""))


def ico_bytes() -> bytes:
    # ICO 内嵌 32bpp DIB，像素自下而上，附 1bpp AND mask。
    rows = bytearray()
    for y in reversed(range(SIZE)):
        for x in range(SIZE):
            r, g, b, a = pixel(x, y)
            rows.extend((b, g, r, a))
    mask_row = ((SIZE + 31) // 32) * 4
    dib = struct.pack("<IiiHHIIiiII", 40, SIZE, SIZE * 2, 1, 32, 0, len(rows), 0, 0, 0, 0)
    dib += bytes(rows) + bytes(mask_row * SIZE)
    header = struct.pack("<HHH", 0, 1, 1)
    entry = struct.pack("<BBBBHHII", SIZE, SIZE, 0, 0, 1, 32, len(dib), 22)
    return header + entry + dib


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / "icon.ico").write_bytes(ico_bytes())
    (OUT / "icon.png").write_bytes(png_bytes())
    print(f"generated {OUT / 'icon.ico'} and {OUT / 'icon.png'}")


if __name__ == "__main__":
    main()
