#!/usr/bin/env python3
# run.py PORT KEYS: the dial on the Sunton reset, its start line, then each
# key sent and its summary line printed.
import sys, time, serial, subprocess
port, keys = sys.argv[1], sys.argv[2] if len(sys.argv) > 2 else "tsfvj"
subprocess.run(["espflash", "reset", "--chip", "esp32c3", "--port", port], capture_output=True)
time.sleep(0.3)
s = serial.Serial(port, 115200, timeout=0.2)
def lines(until, secs):
    t, out = time.time(), []
    buf = b""
    while time.time() - t < secs:
        buf += s.read(4096)
        while b"\n" in buf:
            l, buf = buf.split(b"\n", 1)
            l = l.decode(errors="replace").rstrip()
            print(l, flush=True)
            if until(l):
                return
    print("(timeout)")
lines(lambda l: l.startswith("touch:"), 8)
for k in keys:
    s.write(k.encode())
    lines(lambda l: ":" in l and (l.split(":")[0] in ("slow, 2°", "fast, 12°", "values, 2.7°", "jumps, 270°", "touch read", "circles") or l.startswith("lines: the fan") or l.startswith("celis: shown") or l.startswith("bezier: shown")), 30)
