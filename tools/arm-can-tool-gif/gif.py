#!/usr/bin/env python3
# SPDX-License-Identifier: MIT-0
# Copyright (c) 2026 Koen De Vleeschauwer

"""The frames of main.rs (NNN-MS.pnm) as an animated GIF, looping; the
panel's rounded corners (radius 45, the at32f405-app's 240 x 280) made
transparent, as the panel shows them; another radius as a third argument
(120 on 240 x 240: the round GC9A01, all outside the circle). Needs Pillow.

    python3 gif.py frames ../../docs/arm-can-tool-menu.gif [RADIUS]
"""

import glob
import os
import sys

from PIL import Image

RADIUS = 45


def hidden(x, y, w, h, r):
    dx, dy = min(x, w - 1 - x), min(y, h - 1 - y)
    return dx < r and dy < r and (r - dx - 0.5) ** 2 + (r - dy - 0.5) ** 2 > r ** 2


def main():
    src, out = sys.argv[1], sys.argv[2]
    radius = int(sys.argv[3]) if len(sys.argv) > 3 else RADIUS
    files = sorted(glob.glob(os.path.join(src, "*.pnm")))
    rgbs = [Image.open(f).convert("RGB") for f in files]
    times = [int(os.path.basename(f).split("-")[1].split(".")[0]) for f in files]
    w, h = rgbs[0].size
    mask = [(x, y) for y in range(h) for x in range(w) if hidden(x, y, w, h, radius)]
    # one palette for all frames: 255 colours of them all, index 255 the
    # transparent corners
    strip = Image.new("RGB", (w, h * len(rgbs)))
    for i, im in enumerate(rgbs):
        strip.paste(im, (0, h * i))
    pal = strip.quantize(colors=255, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE)
    palette = pal.getpalette()[: 255 * 3] + [255, 0, 255]
    pal.putpalette(palette)
    frames = []
    for im in rgbs:
        p = im.quantize(palette=pal, dither=Image.Dither.NONE)
        px = p.load()
        for x, y in mask:
            px[x, y] = 255
        frames.append(p)
    frames[0].save(out, save_all=True, append_images=frames[1:], duration=times, loop=0,
                   transparency=255, disposal=1, optimize=True)
    print(f"{out}: {len(frames)} frames, {sum(times) / 1000:.1f} s, {os.path.getsize(out)} bytes")


if __name__ == "__main__":
    main()
