#!/usr/bin/env python3
# SPDX-License-Identifier: MIT-0
# Copyright (c) 2026 Koen De Vleeschauwer
"""frames2.py FRAMES.bin NAMES.txt OUT.txt: the frames of host_ref.c (the
rows in FRAMES.bin.rows) and the names a program of mui_2bpp wrote: per
frame its number, the tile rows written, the SHA-256 of the screen and its
name (without the count of tile rows)"""
import hashlib, re, sys
FRAME = 240 * 240 * 3 // 2
data = open(sys.argv[1], 'rb').read()
rows = open(sys.argv[1] + '.rows').read().splitlines()
names = open(sys.argv[2], encoding='utf-8').read().splitlines()
assert len(data) == FRAME * len(rows) == FRAME * len(names), (len(data) // FRAME, len(rows), len(names))
with open(sys.argv[3], 'w', encoding='utf-8') as f:
    for i, (r, name) in enumerate(zip(rows, names)):
        h = hashlib.sha256(data[i * FRAME:(i + 1) * FRAME]).hexdigest()
        name = re.sub(r' \(\d+ tile rows\)$', '', name)
        f.write(f'{i} {r} {h} {name}\n')
