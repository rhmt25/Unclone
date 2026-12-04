# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Rahmat Hidayat
"""Bangkitkan ikon aplikasi: dua lembar bertumpuk, lembar depan berwarna aksen.

Jalankan dari akar repo: python tools/buat_ikon.py
Hanya memakai pustaka bawaan Python.
"""

import struct
import zlib
from pathlib import Path

OUT = Path(__file__).resolve().parent.parent / "crates" / "unclone-gui" / "assets" / "icon"
ACCENT = (0x24, 0x57, 0xC5)
BACK = (0x9A, 0xA1, 0xAC)
WHITE = (0xFF, 0xFF, 0xFF)
SS = 4  # supersampling


def inside_round_rect(x, y, x0, y0, x1, y1, r):
    if not (x0 <= x <= x1 and y0 <= y <= y1):
        return False
    cx = min(max(x, x0 + r), x1 - r)
    cy = min(max(y, y0 + r), y1 - r)
    return (x - cx) ** 2 + (y - cy) ** 2 <= r * r


def color_at(x, y):
    """Warna pada koordinat 0..1, atau None bila tembus pandang."""
    front = (0.30, 0.30, 0.94, 0.94)
    if inside_round_rect(x, y, *front, 0.12):
        # Dua garis putih menandai isi lembar.
        for top in (0.50, 0.68):
            if inside_round_rect(x, y, 0.43, top, 0.81, top + 0.07, 0.035):
                return WHITE
        return ACCENT
    # Celah di sekeliling lembar depan agar tetap terbaca di 16 px.
    gap = (front[0] - 0.06, front[1] - 0.06, front[2] + 0.06, front[3] + 0.06)
    if inside_round_rect(x, y, *gap, 0.17):
        return None
    if inside_round_rect(x, y, 0.06, 0.06, 0.70, 0.70, 0.12):
        return BACK
    return None


def render(size):
    data = bytearray()
    for py in range(size):
        for px in range(size):
            r = g = b = n = 0
            for sy in range(SS):
                for sx in range(SS):
                    c = color_at((px + (sx + 0.5) / SS) / size, (py + (sy + 0.5) / SS) / size)
                    if c:
                        r += c[0]
                        g += c[1]
                        b += c[2]
                        n += 1
            if n:
                data += bytes((r // n, g // n, b // n, 255 * n // (SS * SS)))
            else:
                data += bytes(4)
    return bytes(data)


def png(size):
    raw = render(size)
    rows = b"".join(b"\0" + raw[y * size * 4 : (y + 1) * size * 4] for y in range(size))

    def chunk(kind, body):
        return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))

    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(rows, 9))
        + chunk(b"IEND", b"")
    )


def ico(sizes):
    images = [png(s) for s in sizes]
    offset = 6 + 16 * len(sizes)
    head = struct.pack("<HHH", 0, 1, len(sizes))
    for size, image in zip(sizes, images):
        dim = 0 if size >= 256 else size
        head += struct.pack("<BBBBHHII", dim, dim, 0, 0, 1, 32, len(image), offset)
        offset += len(image)
    return head + b"".join(images)


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / "unclone.ico").write_bytes(ico([16, 24, 32, 48, 64, 128, 256]))
    for size in (256, 512):
        (OUT / f"unclone-{size}.png").write_bytes(png(size))
    (OUT / "unclone-64.rgba").write_bytes(render(64))
    print("ikon ditulis ke", OUT)


if __name__ == "__main__":
    main()
