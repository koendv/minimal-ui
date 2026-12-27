# show_arcw.py VAR WORDS: the words of run.sh for arcw_bench.c
import sys
NAMES = [f"{k} r {r:3d} w {w:2d}" for k in ("ring", "dial") for r, w in ((10, 2), (40, 6), (100, 12), (30, 60))]
NAMES += ["track r 112 w 16"] + [f"gauge {s:3d} deg" for s in (45, 90, 135, 180, 225, 270)]
var = ["the old arc, 8 bpp", "the old arc, 4 bpp", "the new arc, 8 bpp", "the new arc, 4 bpp"][int(sys.argv[1])]
w = [int(x, 16) for x in sys.argv[2:]]
clk, v = w[2], w[4:]
print(f"  {var}: bytes but the half turn {v[30]:08x}, all {v[31]:08x}; stack {v[16]} bytes")
for c, n in enumerate(NAMES):
    print(f"    {n:18s} {v[c]:9d} cycles {v[c] * 1e6 / clk:9.1f} us")
