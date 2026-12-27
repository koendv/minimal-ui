# show.py WORDS...: the thick line three ways, cycles at 64 MHz
import sys
w = [int(x, 16) for x in sys.argv[1:]]
assert w[0] == 0xBE4C0001 and w[1] == 1, "not done"
v = w[4:]
print("  %-6s %5s  %9s %9s %9s  %6s %6s" % ("angle", "width", "rows", "Celis", "Celis true", "C/rows", "Ct/rows"))
for c in range(8):
    r, s, t = v[3 * c:3 * c + 3]
    print("  %-6s %5d  %9d %9d %9d  %6.2f %6.2f" % ("%d°" % [0, 30, 45, 70][c // 2], [3, 17][c % 2], r, s, t, s / r, t / r))
print("  lit at 45°, width 17: rows %d, Celis %d, Celis true %d; stack %d bytes" % (v[24], v[25], v[26], w[3]))
