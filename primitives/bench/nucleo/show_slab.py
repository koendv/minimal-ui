# show_slab.py VAR WORDS: the words of run.sh for slab_bench.c; SCAN=1
# in the environment: those of its -DSCAN build
import os, sys
NAMES = [f"{a:2d} deg, w {w:2d}" for a in (0, 30, 45, 70) for w in (2, 8, 16)] + [
    "70 deg, w 8, strips of 16", "fan of 24 slabs", "traces: slabs, draw", "traces: slabs, rows",
    "traces: lines", "traces: slabs, strips", "traces: lines, strips"]
var = ["primitives (pair << 4 | level)", "minimal-draw, 8 bpp", "minimal-draw, 4 bpp"][int(sys.argv[1])]
w = [int(x, 16) for x in sys.argv[2:]]
clk, v = w[2], w[4:]
if os.environ.get("SCAN"):
    print(f"  {var}, rows / cols: stack {v[24]} bytes; bytes rows != cols {v[25]:03x}, draw != rows {v[26]:03x}")
    for c, n in enumerate(NAMES[:12]):
        r, k = v[c], v[12 + c]
        print(f"    {n:16s} rows {r * 1e6 / clk:8.1f} us  cols {k * 1e6 / clk:8.1f} us  cols/rows {k / r:5.2f}")
    sys.exit()
print(f"  {var}: levels {v[30]:08x}, bytes {v[31]:08x}; stack {v[19]} bytes (0 to 13), {v[20]} (traces)")
for c, n in enumerate(NAMES):
    print(f"    {n:28s} {v[c]:9d} cycles {v[c] * 1e6 / clk:9.1f} us")
print(f"  bytes: traces draw = rows {v[21]}, slabs strips = whole {v[22]}, lines strips = whole {v[23]}")
