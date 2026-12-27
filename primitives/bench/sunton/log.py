#!/usr/bin/env python3
# log.py PORT SECONDS FILE: the console of the dial written to FILE, a line
# as it comes, for SECONDS.
import sys, time, serial
port, secs, path = sys.argv[1], float(sys.argv[2]), sys.argv[3]
s = serial.Serial(port, 115200, timeout=0.2)
t = time.time()
with open(path, "w") as f:
    while time.time() - t < secs:
        b = s.read(4096)
        if b:
            f.write(b.decode(errors="replace"))
            f.flush()
