# show.py WORDS...: the ring bench's results, cycles at 64 MHz: the row split
# into the walks, the bands, the fills and the rest; the call taken out, the
# rows the ring misses taken out of the walks
import sys
w = [int(x, 16) for x in sys.argv[1:]]
assert w[0] == 0xBE4C0001 and w[1] == 1, "not done"
v = w[4:]
call = v[30] / 240
miss = v[29] / 240 - call
names = ["r 10, w 2", "r 40, w 5", "r 100, w 12", "disc r 30"]
print("  the call %.1f cycles; a row the ring misses %.1f besides the call" % (call, miss))
print("  %-12s %4s %6s  %7s  %7s %7s %7s %7s %7s   per touched row: %s" % ("ring", "rows", "lit px", "row", "missed", "walks", "bands", "fills", "rest", "walks bands fills rest"))
for c, n in enumerate(names):
    t, h, wk, wb, wf, rows = v[6 * c:6 * c + 6]
    px = v[24 + c]
    missed = (240 - rows) * miss
    walks = wk - v[30] - missed
    bands = wb - wk
    fills = wf - wk
    rest = t - wb - wf + wk
    print("  %-12s %4d %6d  %7d  %7d %7d %7d %7d %7d   %5.0f %5.0f %5.0f %4.0f   %08x" % (
        n, rows, px, t - v[30], missed, walks, bands, fills, rest, walks / rows, bands / rows, fills / rows, rest / rows, h))
