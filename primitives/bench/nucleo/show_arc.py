# show_arc.py VAR WORDS: the words of run.sh for arc_bench.c
import sys
NAMES = [f"{k} r {r:3d} w {w:2d}" for k in ("ring", "arc ") for r, w in ((10, 2), (40, 5), (100, 12), (30, 60))]
var = ["primitives (WuRing; the dial)", "minimal-draw, 8 bpp", "minimal-draw, 4 bpp"][int(sys.argv[1])]
w = [int(x, 16) for x in sys.argv[2:]]
clk, v = w[2], w[4:]
print(f"  {var}: levels of the rings {v[30]:08x}, bytes {v[31]:08x}; stack {v[8]} bytes")
for c, n in enumerate(NAMES):
    print(f"    {n:16s} {v[c]:9d} cycles {v[c] * 1e6 / clk:9.1f} us")
