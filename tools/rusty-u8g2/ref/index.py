#!/usr/bin/env python3
# SPDX-License-Identifier: BSD-2-Clause
# Copyright (c) 2026 Koen De Vleeschauwer
"""index.py CASES.txt FRAME OUT ROWS=BIN...: the frames of the C programs,
one file per page height, into OUT.bin, a frame per case and page height
in the order of the arguments, and OUT.txt, a line per frame: the number
of the case, the page height in tile rows, the SHA-256 of the frame and
the case."""
import hashlib, sys
cases = open(sys.argv[1], encoding='utf-8').read().splitlines()
size = int(sys.argv[2])
out = sys.argv[3]
pages = []
for arg in sys.argv[4:]:
    rows, path = arg.split('=')
    data = open(path, 'rb').read()
    assert len(data) == size * len(cases), (path, len(data) // size, len(cases))
    pages.append((rows, data))
with open(out + '.bin', 'wb') as b, open(out + '.txt', 'w', encoding='utf-8') as t:
    for n, case in enumerate(cases):
        for rows, data in pages:
            f = data[n * size:(n + 1) * size]
            b.write(f)
            t.write(f'{n} {rows} {hashlib.sha256(f).hexdigest()} {case}\n')
