# show_line2.py VAR WORDS: the words of run.sh for line2_bench.c
import sys
NAMES = [f"{a:2d} deg, w {w:2d}" for a in (0, 30, 45, 70) for w in (2, 8, 16)] + ["70 deg, w 8, strips of 16", "fan of 24 lines", "70 deg, w 8, strips, rows"]
var = ["primitives (pair << 4 | level)", "minimal-draw, 8 bpp", "minimal-draw, 4 bpp"][int(sys.argv[1])]
w = [int(x, 16) for x in sys.argv[2:]]
clk, v = w[2], w[4:]
print(f"  {var}: levels {v[30]:08x}, bytes {v[31]:08x}")
for c, n in enumerate(NAMES):
    print(f"    {n:28s} {v[c]:8d} cycles {v[c] * 1e6 / clk:8.1f} us  stack {v[15 + c]:4d} bytes")
