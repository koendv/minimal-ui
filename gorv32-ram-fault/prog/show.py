#!/usr/bin/env python3
"""The results of btest and speed: show.py [-v] FILE...  -v: the records too."""
import struct, sys
NAMES = ["bytes asc", "bytes desc", "halfwords asc", "halfwords desc", "words asc", "words desc", "nibbles asc"]
args = sys.argv[1:]
verbose = "-v" in args
for f in [a for a in args if a != "-v"]:
    d = open(f, "rb").read()
    w = struct.unpack("<%dI" % (len(d) // 4), d)
    if w[0] == 0x5EED5EED:
        print(f"{f}: cycles a loop: word store {w[1]/4096:.1f}, word load {w[2]/4096:.1f}, "
              f"byte store {w[3]/16384:.1f}, byte load {w[4]/16384:.1f}")
        continue
    if w[0] == 0x5EEB0000:
        print(f"{f}: {w[2]} wrong words, {w[3]} with address bit 2 set; bits 1->0 {w[4]}, 0->1 {w[5]}; "
              f"the next store has a 0 at {w[6]} of the lost bits; {w[7]:,} cycles")
        print(f"  wrong of {w[1]} words stored, with 0 to 15 nops in the loop:")
        for k, n in enumerate([f"{d}, {s}, {a}" for d in ("down", "up") for s in ("store", "store and read") for a in ("halfway", "aligned")]):
            print(f"  {n:30} " + " ".join(f"{c:4}" for c in w[8 + 16 * k: 24 + 16 * k]))
        continue
    if w[0] != 0x600DD00E or w[1] != 6:
        print(f"{f}: NOT FINISHED")
        continue
    bad, same, once, later, lost, gained, cycles, nrec = w[2], w[3], w[4:11], w[11:18], w[18], w[19], w[20], w[21]
    print(f"{f}: {bad} wrong; at once {sum(once)}, after the pass {sum(later)}; "
          f"same again {same}; bits 1->0 {lost}, 0->1 {gained}; {cycles:,} cycles")
    if sum(once) + sum(later) != bad:
        print("  the counters do not add up")
    if bad:
        print("  after the pass: " + ", ".join(f"{n} {c}" for n, c in zip(NAMES, later)))
    if verbose:
        for i in range(min(nrec, 112)):
            p, a, g, want = w[22 + 4 * i: 26 + 4 * i]
            print(f"  seed {p >> 4 & 15} {NAMES[p & 15]:14} {'after the pass' if p & 0x100 else 'at once':14} "
                  f"{a:#010x}: {g:#04x}, want {want:#04x}")
