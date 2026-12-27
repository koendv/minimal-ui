# show_line.py WORDS: the words of run.sh for line.c
import sys
NAMES = {c: f"{a:2d} deg, w {w:2d}" for c, (a, w) in enumerate((a, w) for a in (0, 30, 45, 70) for w in (2, 8, 16))}
NAMES[13] = "fan of 24 lines"
w = [int(x, 16) for x in sys.argv[1:]]
clk, stack, v = w[2], w[3], w[4:]
print(f"  stack: whole firmware {stack} bytes, the render at most {v[30]} bytes; heap in use about {v[31]} bytes")
for c, n in NAMES.items():
    d = v[c] - v[14 + c]
    print(f"    {n:16s} {d:8d} cycles {d * 1e6 / clk:8.1f} us  (shown {v[c]}, hidden {v[14 + c]})")
