# show_line.py SECOND WORDS...: the thick line by rows and by the second way
# (1 Murphy's walk, 2 the columns, 3 draw, 4 the slab), cycles at 64 MHz
import sys
name = {1: "Murphy", 2: "cols", 3: "draw", 4: "slab"}[int(sys.argv[1])]
w = [int(x, 16) for x in sys.argv[2:]]
assert w[0] == 0xBE4C0001 and w[1] == 1, "not done"
v = w[4:]
print("  %-7s %5s  %8s %8s  %6s" % ("angle", "width", "rows", name, "2nd/rows"))
for c in range(12):
    r, m = v[2 * c], v[2 * c + 1]
    print("  %-7s %5d  %8d %8d  %6.2f" % ("%d°" % [0, 30, 45, 70][c // 3], [2, 8, 16][c % 3], r, m, m / r))
print("  frames that differ: %d; checksum of the rows frames %08x; lit at 30°: %s; stack %d bytes" % (v[24], v[25], v[26:29], w[3]))
