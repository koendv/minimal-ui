#!/usr/bin/env python3
"""The results of btest, btest16 or btestx: done, passes, wrong bytes, the
records by pass and byte lane; btestx's cycles.  speed's: cycles a loop."""
import struct, sys
from collections import Counter
NAMES = {0: "sb asc", 1: "sb desc", 2: "sh asc", 3: "sh desc", 4: "sw asc", 5: "sw desc", 6: "nibble"}
for f in sys.argv[1:]:
    d = open(f, "rb").read()
    w = struct.unpack("<%dI" % (len(d) // 4), d)
    if w[0] == 0x5eed5eed:
        print(f"{f}: word store {w[1]/4096:.1f}, word load {w[2]/4096:.1f}, byte store {w[3]/16384:.1f}, byte load {w[4]/16384:.1f} cycles a loop")
        continue
    c = Counter((NAMES[w[4 + 4 * i] & 15], w[5 + 4 * i] & 3) for i in range(min(w[3], 96)))
    cyc = f", {w[388]:,} cycles" if len(w) > 388 else ""
    print(f"{f}: done {w[0] == 0x600dd00e}, passes {w[1]}, wrong bytes {w[2]}{cyc}")
    for (p, lane), n in sorted(c.items()):
        print(f"  {p:8} byte {lane}: {n} of the first 96 records")
    for i in range(min(w[3], 6)):
        p, a, g, want = w[4 + 4 * i: 8 + 4 * i]
        print(f"  seed {p >> 4 & 15} {NAMES[p & 15]:8} {'after the pass' if p & 0x100 else 'read at once  '} {a:#010x}: {g:#04x}, want {want:#04x}")
