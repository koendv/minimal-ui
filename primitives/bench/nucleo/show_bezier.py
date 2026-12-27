# show.py WORDS...: the quadratic Bézier at i128, i64 and i32, at 64 MHz
import sys
w = [int(x, 16) for x in sys.argv[1:]]
assert w[0] == 0xBE4C0001 and w[1] == 1, "not done"
v = w[4:]
names = ["gentle arc", "strong arch", "sharp turn", "small curve"]
print("  %-12s %-6s %6s  %10s %10s %10s  %6s %6s" % ("curve", "mode", "pixels", "i128", "i64", "i32", "i128/32", "i64/32"))
for c in range(4):
    for m in range(2):
        a, b, d = v[6 * c + 3 * m:6 * c + 3 * m + 3]
        print("  %-12s %-6s %6d  %7.2f ms %7.2f ms %7.2f ms  %6.1f %6.1f" % (names[c], ["alias", "aa"][m], v[24 + c], a / 64000, b / 64000, d / 64000, a / d, b / d))
print("  i64 frames unlike i128: %d; i32 pixels unlike i128: %d; stack %d bytes" % (v[28], v[29], w[3]))
