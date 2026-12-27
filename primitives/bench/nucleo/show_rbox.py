# show_rbox.py WORDS...: the rounded box's cases, cycles at 64 MHz
import sys
w = [int(x, 16) for x in sys.argv[1:]]
assert w[0] == 0xBE4C0001 and w[1] == 1, "not done"
v = w[4:]
names = ["button 224x32 r8, const", "button 224x32 r8, run time", "pill 224x32 r16, const", "panel 200x120 r16, const",
         "panel 200x120 r16, run time", "plain box 224x32", "the corner alone, r16", "the corner alone, r255",
         "button frame t2", "button frame t1", "focus move: clear 2, frame + fill"]
for c in range(11):
    print("  %-30s %8d cycles %8.1f us" % (names[c], v[c], v[c] / 64))
print("  checksum %08x; const = run time: button %s, panel %s; stack %d bytes" % (v[11], bool(v[12] & 1), bool(v[12] & 2), w[3]))
