#!/usr/bin/env python3
"""The recorded wrong bytes of btest against the data of the next store.
analyse.py FILE...   a descending pass stores a word (or its two halfwords),
then the word below it. For each bit lost: what does the word below have there?"""
import struct, sys
from collections import Counter
M = 0xFFFFFFFF
def val(s, a):  # as in btest.c
    x = ((a * 2654435761) & M) ^ s
    x ^= x >> 15; x = (x * 2246822519) & M; x ^= x >> 13
    return x
def word(p, a):  # the word that the pass stores at a
    s = p >> 4 & 15
    if p & 15 == 5: return val(s + 12, a)
    if p & 15 == 3: return val(s + 8, a) & 0xFFFF | (val(s + 8, a + 2) & 0xFFFF) << 16
    raise SystemExit("a record of another pass than halfwords or words descending")
runs = total = lost = gained = 0
n, odd, below, other = 0, 0, Counter(), 0
for f in sys.argv[1:]:
    d = open(f, "rb").read()
    w = struct.unpack("<%dI" % (len(d) // 4), d)
    if w[0] != 0x600DD00E or not w[2]: continue
    runs += 1; total += w[2]; lost += w[18]; gained += w[19]
    for i in range(w[21]):
        p, addr, got, want = w[22 + 4 * i: 26 + 4 * i]
        a, lane = addr & 0x7FFC, 8 * (addr & 3)
        if "bare64" not in f: a &= 0x3FFC
        assert word(p, a) >> lane & 0xFF == want
        n += 1; odd += addr >> 2 & 1
        for b in range(8):
            if (want & ~got) >> b & 1: below[word(p, a - 4) >> (lane + b) & 1] += 1
print(f"{runs} runs with errors: {total} wrong bytes, bits 1->0 {lost}, 0->1 {gained}")
print(f"{n} wrong bytes recorded, {odd} of them with address bit 2 set")
print(f"of the {sum(below.values())} bits lost in these, the next store, to the word below, has a 0 at {below[0]}, a 1 at {below[1]}")
