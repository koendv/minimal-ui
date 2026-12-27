# show_wu.py WORDS...: Ring against two Wu circles, cycles at 64 MHz
import sys
w = [int(x, 16) for x in sys.argv[1:]]
assert w[0] == 0xBE4C0001 and w[1] == 1, "not done"
v = w[4:]
names = ["r 10, w 2", "r 40, w 5", "r 100, w 12", "disc r 30"]
print("  %-12s %6s  %8s %8s %8s  %6s %6s  %5s  %s" % ("ring", "lit px", "Ring", "Wu", "Wu, halves", "Wu/Ring", "halves", "differ", "checksums Ring, Wu"))
for c, n in enumerate(names):
    t, tw, th, hr, hw, d, lit = v[7 * c:7 * c + 7]
    print("  %-12s %6d  %8d %8d %8d    %5.2f  %5.2f  %5d  %08x %08x" % (n, lit, t, tw, th, tw / t, th / t, d, hr, hw))
print("  largest difference %d level(s); Wu halves against the mirrored Wu: %d frames differ; stack %d bytes" % (v[28], v[29], w[3]))
print("  r 100, w 12: Ring %.2f ms, Wu %.2f ms, Wu halves %.2f ms" % (v[14] / 64000, v[15] / 64000, v[16] / 64000))
