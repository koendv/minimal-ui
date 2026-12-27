# show.py WORDS: the words of run.sh for rbox.c
import sys
NAMES = {0: "button r8", 2: "pill r16", 3: "panel r16", 5: "plain box", 8: "frame t2", 9: "frame t1", 10: "focus move"}
w = [int(x, 16) for x in sys.argv[1:]]
clk, stack, v = w[2], w[3], w[4:]
print(f"  stack: whole firmware {stack} bytes, the render at most {v[30]} bytes; heap in use about {v[31]} bytes")
for c, n in NAMES.items():
    d = v[c] - v[11 + c]
    print(f"    {n:12s} {d:8d} cycles {d * 1e6 / clk:8.1f} us  (shown {v[c]}, hidden {v[11 + c]})")
