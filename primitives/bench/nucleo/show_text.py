# show_text.py VAR WORDS: the words of run.sh for text_bench.c
import sys
NAMES = ["one line", "the menu"]
var = ["minimal-ui's Canvas, 2 bpp", "minimal-draw, 8 bpp", "minimal-draw, 4 bpp"][int(sys.argv[1])]
w = [int(x, 16) for x in sys.argv[2:]]
clk, v = w[2], w[4:]
print(f"  {var}: levels {v[30]:08x}, bytes {v[31]:08x}; stack {v[8]} bytes")
for c, n in enumerate(NAMES):
    print(f"    {n:16s} {v[c]:9d} cycles {v[c] * 1e6 / clk:9.1f} us")
