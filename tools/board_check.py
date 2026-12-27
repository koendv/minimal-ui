#!/usr/bin/env python3
# SPDX-License-Identifier: MIT-0
# Copyright (c) 2026 Koen De Vleeschauwer
"""
board_check.py: the demo menu on the board, against the reference: resets
the board (built with the feature stream), sends the keys of the demo of
mui_2bpp (tests/demo.rs) as console keys, a character each (n, 1), one at a
time after the "done" of the one before, and rebuilds the frames from the
SPI stream on the console ("c HEX", "d HEX", "r RUNS", "f"): a model of the
display's RAM, as minimal-ui's sim. Each frame, the screen (240 x 240 from RAM
row BOARD_Y_OFFSET, default 20: the ST7789 240 x 280; 0 for the GC9A01) and
the tile rows written, against tests/ref/data/demo.txt. Last the key i:
the PNM bitmap the board prints (built with the feature image too), the
same as the last frame.
The about form shows the board's own display memory, not the reference's
14.6 KB: while it is on the screen (from "the about form" to the next
whole screen) the screen is not compared, only the tile rows written.
BOARD_DEPTH=8 or 4: the board built at 8 or 4 bpp, against
tests/ref/data/demo8.txt or demo4.txt, the key t (the dark theme) after
the demo's keys, as tests/demo.rs.
Needs pyserial. The board is reset by RTS (the ESP32), or by the command
in BOARD_RESET (the Nucleo-G0B1RE).

usage: board_check.py PORT [LOG]
"""
import hashlib
import os
import subprocess
import sys
import time
import serial

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
# the keys of tests/demo.rs: n next, p prev, s select, u up, d down, 1 2 the
# status changes
KEYS = "npsssnsnuud" + "1" + "nnsnsuunnspsnn" + "2" + "snsns"
# the depth of the board's build: 2, or 8 or 4, the dark theme last
DEPTH = os.environ.get("BOARD_DEPTH", "2")
if DEPTH != "2":
    KEYS += "t"
# the RAM row of the screen's top: the ST7789 240 x 280, 20; the GC9A01, 0
Y_OFFSET = int(os.environ.get("BOARD_Y_OFFSET", "20"))


class St7789:
    """the RAM of the ST7789, CASET, RASET, RAMWR, 12 bits per pixel"""

    def __init__(self):
        self.ram = [[0] * 240 for _ in range(320)]
        self.xs, self.xe, self.ys, self.ye = 0, 239, 0, 319
        self.x = self.y = 0
        self.rows = set()

    def command(self, b):
        cmd, args = b[0], b[1:]
        self.cmd = cmd
        if cmd == 0x2C:
            self.x, self.y = self.xs, self.ys

    def args(self, b):
        if len(b) == 4 and self.cmd in (0x2A, 0x2B):
            lo, hi = b[0] << 8 | b[1], b[2] << 8 | b[3]
            if self.cmd == 0x2A:
                self.xs, self.xe = lo, hi
            else:
                self.ys, self.ye = lo, hi

    def pixel(self, c):
        if self.x < 240 and self.y < 320:
            self.ram[self.y][self.x] = c
            self.rows.add(self.y)
        self.x += 1
        if self.x > self.xe:
            self.x = self.xs
            self.y += 1
            if self.y > self.ye:
                self.y = self.ys

    def unit(self, a, b, c):
        self.pixel(a << 4 | b >> 4)
        self.pixel((b & 15) << 8 | c)

    def screen(self):
        out = bytearray()
        for y in range(Y_OFFSET, Y_OFFSET + 240):
            row = self.ram[y]
            for x in range(0, 240, 2):
                c0, c1 = row[x], row[x + 1]
                out += bytes([c0 >> 4, (c0 & 15) << 4 | c1 >> 8, c1 & 255])
        return bytes(out)


def main():
    port = sys.argv[1]
    logpath = sys.argv[2] if len(sys.argv) > 2 else os.path.join(ROOT, "target", "board.log")
    s = serial.Serial(port, 115200, timeout=0.05)
    if os.environ.get("BOARD_RESET"):
        # e.g. the Nucleo: BOARD_RESET="probe-rs reset --chip STM32G0B1RETx"
        subprocess.run(os.environ["BOARD_RESET"].split(), check=True, capture_output=True)
    else:
        # the ESP32: EN by RTS
        s.dtr = False
        s.rts = True
        time.sleep(0.1)
        s.rts = False
    log = open(logpath, "w")
    buf = b""

    def wait(n, timeout=120):
        nonlocal buf
        t = time.time()
        while time.time() - t < timeout:
            buf += s.read(65536)
            while b"\n" in buf:
                line, buf = buf.split(b"\n", 1)
                line = line.decode(errors="replace").rstrip("\r")
                log.write(line + "\n")
                if line.startswith(f"done {n} "):
                    return line
        sys.exit(f"board_check.py: no 'done {n}'")

    print(wait(0))
    for i, key in enumerate(KEYS + "i", 1):
        s.write(key.encode())
        print(wait(i, 300))
    log.close()

    want = [l.split(" ", 4) for l in open(os.path.join(ROOT, "tests", "ref", "data", "demo.txt" if DEPTH == "2" else f"demo{DEPTH}.txt"), encoding="utf-8").read().splitlines()]
    m = St7789()
    frames = []
    for line in open(logpath):
        line = line.rstrip("\n")
        kind, _, data = line.partition(" ")
        if kind == "c":
            m.command(bytes.fromhex(data))
        elif kind == "d":
            m.args(bytes.fromhex(data))
        elif kind == "r":
            for i in range(0, len(data), 8):
                u = bytes.fromhex(data[i + 2:i + 8])
                for _ in range(int(data[i:i + 2], 16)):
                    m.unit(*u)
        elif line == "f":
            rows = sorted(m.rows)
            lo, hi = ((rows[0] - Y_OFFSET) // 8, (rows[-1] - Y_OFFSET) // 8) if rows else (0, 0)
            frames.append((lo, hi, hashlib.sha256(m.screen()).hexdigest()))
            m.rows = set()
    bad = 0
    about = False
    skipped = []
    for (lo, hi, h), w in zip(frames, want):
        if "the about form" in w[4]:
            about = True
        elif (w[1], w[2]) == ("0", "29"):
            about = False
        if about:
            skipped.append(w[0])
        same = about or h == w[3]
        ok = same and str(lo) == w[1] and str(hi) == w[2]
        if not ok:
            bad += 1
            print(f"frame {w[0]} ({w[4]}): rows {lo}-{hi}, want {w[1]}-{w[2]}{'' if same else ', the screen differs'}")
    print(f"board_check.py: the about form, frames {', '.join(skipped)}: the screen not compared (the board's own display memory)")
    # the PNM bitmap of the key i: the colours of the last frame
    text = open(logpath).read()
    pnm = text[text.index("-- screen pnm --"):text.index("-- end --")].split()
    assert pnm[4:8] == ["P3", "240", "240", "15"], pnm[:8]
    v = [int(x) for x in pnm[8:]]
    out = bytearray()
    for i in range(0, len(v), 6):
        c0 = v[i] << 8 | v[i + 1] << 4 | v[i + 2]
        c1 = v[i + 3] << 8 | v[i + 4] << 4 | v[i + 5]
        out += bytes([c0 >> 4, (c0 & 15) << 4 | c1 >> 8, c1 & 255])
    pnm_ok = hashlib.sha256(bytes(out)).hexdigest() == want[-1][3]
    print(f"board_check.py: the key i: {'the same as' if pnm_ok else 'NOT the same as'} the last frame")
    frames = frames[:len(want)]
    print(f"board_check.py: {len(frames)} frames, {bad} differ from the reference ({len(want)} frames)")
    sys.exit(1 if bad or len(frames) != len(want) or not pnm_ok else 0)


if __name__ == "__main__":
    main()
