# show_trace.py WAYS WORDS...: the four traces three ways (WAYS: 0 the
# lines, 1 the slabs, 2 the columns, 5 the polyline), cycles at 64 MHz, and
# the pixels lit; the lines' time split. 6 the vertical lines: 240
# samples only, a pixel wide whatever the width
import sys
names = {0: "lines", 1: "slabs", 2: "columns", 5: "polyline", 6: "vlines", 7: "dots"}
ways = [int(x) for x in sys.argv[1].split(",")]
w = [int(x, 16) for x in sys.argv[2:]]
assert w[0] == 0xBE4C0001 and w[1] == 1, "not done"
v = w[4:]
print("  %-8s %5s  %10s %10s %10s   %s" % ("samples", "width", *[names[k] for k in ways], "lit (240 samples)"))
for c in range(0, 18, 3):
    lit = "%d, %d, %d" % (v[18 + c], v[19 + c], v[20 + c]) if c < 9 else ""
    print("  %-8s %5d  %10d %10d %10d   %s" % (["240", "60"][c // 9], c % 9 // 3 + 1, v[c], v[c + 1], v[c + 2], lit))
if ways[0] == 0:
    for k, (n, full) in enumerate([(240, v[3]), (60, v[12])]):
        a, b = v[27 + 2 * k], v[28 + 2 * k]
        print("  lines %d samples, width 2: Line::new %d (%.0f%%), draw's setup %d (%.0f%%), the scan lines %d (%.0f%%), all %d; a segment: %d, %d, %d" % (
            n, a, 100 * a / full, b - a, 100 * (b - a) / full, full - b, 100 * (full - b) / full, full, a / (4 * (n - 1)), (b - a) / (4 * (n - 1)), (full - b) / (4 * (n - 1))))
print("  stack %d bytes" % w[3])
