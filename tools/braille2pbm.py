#!/usr/bin/env python3
# SPDX-License-Identifier: MIT-0
# Copyright (c) 2026 Koen De Vleeschauwer

"""The braille of minimal-ui's `view` as a black and white bitmap (PBM).

`view` (the preview on the PC, or a board's console) prints the screen as
Unicode braille: each character a cell of 2 x 4 pixels, its 8 dots the 8
bits of U+2800..U+28FF, a dot where the pixel is ink. It is a bitmap, not
text: this turns it back into one, to look at or to read by OCR.

    cargo run -- n s v | tools/braille2pbm.py -o screen.pbm
    tools/braille2pbm.py --height 280 --scale 3 console.log -o screen.pbm

A screen is height / 4 lines, empty lines included (a row of blank cells);
lines of other text (a board's `done ...`, `-- exit --`) are skipped. With
several `view`s, the last screen, or each with --all (NAME-1.pbm, ...).
In the bars of the focus, the edit mode and the buttons the braille is
inverted: the bar solid, its text cut out. Colours: `image`, a PNM.
"""

import argparse
import sys

# the bit of the dot (dx, dy) of a cell: Unicode's dots 1-8, as minimal-ui's
# BFB_OFFSETS (print.rs)
BIT = [[0, 3], [1, 4], [2, 5], [6, 7]]


def is_braille_line(line):
    return all(0x2800 <= ord(c) <= 0x28FF for c in line)


def screens(lines, height):
    """The screens in the lines: height / 4 braille lines each."""
    per = height // 4
    rows = [l for l in lines if is_braille_line(l)]
    return [rows[i:i + per] for i in range(0, len(rows) - per + 1, per)]


def bitmap(rows, width):
    """A screen of braille lines as rows of pixels, 1 ink."""
    px = []
    for line in rows:
        block = [[0] * width for _ in range(4)]
        for cx, c in enumerate(line):
            bits = ord(c) - 0x2800
            for dy in range(4):
                for dx in range(2):
                    x = 2 * cx + dx
                    if x < width and bits & (1 << BIT[dy][dx]):
                        block[dy][x] = 1
        px.extend(block)
    return px


def pbm(px, scale):
    """P4, binary: a byte per 8 pixels, 1 black."""
    w, h = len(px[0]) * scale, len(px) * scale
    out = bytearray(f"P4\n{w} {h}\n".encode())
    for row in px:
        wide = [p for p in row for _ in range(scale)]
        line = bytearray()
        for i in range(0, w, 8):
            b = 0
            for k, p in enumerate(wide[i:i + 8]):
                b |= p << (7 - k)
            line.append(b)
        out += bytes(line) * scale
    return bytes(out)


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("file", nargs="?", help="the braille (default: stdin)")
    ap.add_argument("-o", "--out", default="screen.pbm", help="the PBM (default: screen.pbm)")
    ap.add_argument("--width", type=int, default=240, help="pixels (default 240)")
    ap.add_argument("--height", type=int, default=0, help="pixels (default: all the braille lines, one screen)")
    ap.add_argument("--scale", type=int, default=1, help="each pixel N x N, for OCR (default 1)")
    ap.add_argument("--all", action="store_true", help="every screen, NAME-1.pbm, ...")
    a = ap.parse_args()
    text = open(a.file, encoding="utf-8").read() if a.file else sys.stdin.read()
    lines = text.split("\n")
    if lines and lines[-1] == "":
        lines.pop()
    height = a.height or 4 * sum(1 for l in lines if is_braille_line(l))
    found = screens(lines, height)
    if not found:
        sys.exit(f"braille2pbm: no screen of {height // 4} braille lines")
    chosen = list(enumerate(found, 1)) if a.all else [(len(found), found[-1])]
    for n, rows in chosen:
        path = a.out.replace(".pbm", f"-{n}.pbm") if a.all else a.out
        with open(path, "wb") as f:
            f.write(pbm(bitmap(rows, a.width), a.scale))
        print(f"{path}: {a.width * a.scale} x {height * a.scale}", file=sys.stderr)


if __name__ == "__main__":
    main()
