# show_split.py WORDS...: the split of the i32 Bézier, at 64 MHz; the
# chords counted on the PC (CHORDS, 8 numbers: per curve, aliased then aa)
import sys, os
w = [int(x, 16) for x in sys.argv[1:]]
assert w[0] == 0xBE4C0001 and w[1] == 1, "not done"
v = w[4:]
ch = [int(x) for x in os.environ["CHORDS"].split()]
px = [341, 703, 350, 114]
names = ["gentle arc", "strong arch", "sharp turn", "small curve"]
print("  %-12s %-6s %6s %6s  %9s %9s %9s %9s   %8s %8s %8s" % ("curve", "mode", "chords", "pixels", "samples", "+chords", "+walk", "+writes", "/chord", "walk/px", "write/px"))
for c in range(4):
    for m in range(2):
        s0, s1, s2, s3 = v[8 * c + 4 * m:8 * c + 4 * m + 4]
        n = ch[2 * c + m]
        print("  %-12s %-6s %6d %6d  %9d %9d %9d %9d   %8d %8d %8d" % (names[c], ["alias", "aa"][m], n, px[c], s0, s1 - s0, s2 - s1, s3 - s2, (s1 - s0) // max(n, 1), (s2 - s1) // px[c], (s3 - s2) // px[c]))
print("  cycles; the stages' differences: the samples, the chords' setup, the walk of the pixels, the writes; per chord and per (anti-aliased) pixel")
