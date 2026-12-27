# show_ink.py WORDS: the words of run.sh for ink_bench.c, as a table
import sys
NAMES = ["fill, rows, 8", "fill, rows, 4", "fill, short, 8", "fill, short, 4",
         "raise, short, 8", "raise, short, 4", "raise, short, kept, 8", "raise, short, kept, 4",
         "raise, rows, 8", "raise, rows, 4", "vfill, 8", "vfill, 4", "vraise, 8", "vraise, 4",
         "off the strip, 8", "off the strip, 4", "today's raise, short", "today's raise, rows",
         "expand RGB565, 8", "expand RGB565, 4", "expand RGB444, 8", "expand RGB444, 4", "nothing"]
w = [int(x, 16) for x in sys.argv[1:]]
clk, stack, v = w[2], w[3], w[4:]
short = v[25]
nop = v[22]
print(f"  stack {stack} bytes; frame {v[23]} bytes, ink {v[24]} bytes; checksum {v[26]:08x}; short runs {short} pixels")
for c, name in enumerate(NAMES[:-1]):
    px = short if c in (2, 3, 4, 5, 6, 7, 14, 15, 16) else 57600
    cyc = v[c] - nop
    print(f"  {name:24s} {cyc:9d} cycles {cyc * 1e6 / clk:9.1f} us {cyc / px:6.2f} cycles/pixel")
print(f"  {'the call':24s} {nop:9d} cycles")
