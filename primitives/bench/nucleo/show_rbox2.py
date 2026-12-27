# show_rbox2.py VAR WORDS: the words of run.sh for rbox2_bench.c
import sys
NAMES = ["button r8", "button, table at run time", "pill r16", "panel r16", "panel, table at run time",
         "plain box", "corner table r16 alone", "corner table r255 alone", "frame t2", "frame t1", "focus move"]
var = ["primitives (pair << 4 | level)", "minimal-draw, 8 bpp", "minimal-draw, 4 bpp"][int(sys.argv[1])]
w = [int(x, 16) for x in sys.argv[2:]]
clk, v = w[2], w[4:]
print(f"  {var}: checksum {v[22]:08x}")
for c, n in enumerate(NAMES):
    print(f"    {n:28s} {v[c]:8d} cycles {v[c] * 1e6 / clk:8.1f} us  stack {v[11 + c]:4d} bytes")
