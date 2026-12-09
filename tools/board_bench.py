#!/usr/bin/env python3
# SPDX-License-Identifier: MIT-0
# Copyright (c) 2026 Koen De Vleeschauwer
"""
board_bench.py: the menu's stack on a board, as docs/measuring.md says:
flashes an ELF built with the board's stack feature (bench; on the ESP32
and the ESP32-C3, stack), resets the board,
sends the keys, a character each, one after the "done" of the one before,
and prints the most of each stack line (the firmware's high-water, the
menu's part of it, the size of Menu) and the key where the menu's stack is
deepest: that key can differ from run to run, the most does not (the
PY32F030, 2026-11-28: a prev once, home once, 880 bytes both). The whole
console in ELF.log.

usage: board_bench.py BOARD ELF [demo|arm|KEYFILE] [PORT]
BOARD: stm32g0, esp32, esp32c3, at32f405, py32f030
keys: demo, the demo's keys (nnpph, 1, ssh, v; the ESP32-C3 also tt, the
themes); arm, arm_can_tool's walk through all its forms (144 walks); or a
file of keys, its characters but white space. v needs the feature view
in the build. Needs pyserial, probe-rs or espflash.
"""
import re
import subprocess
import sys
import time

import serial

# the demo (Edit::Select): focus moves, home, a status change, into the
# settings form, a focus move, home, braille; before bcae90a nnpph1sshv
DEMO = list("nnpph1snhv")
# for i and j from 0 to 11: home, i entries down, select, j down, select twice
ARM = [k for i in range(12) for j in range(12) for k in "h" + "n" * i + "s" + "n" * j + "ss"]

# chip, default port, how flashed and reset
BOARDS = {
    "stm32g0": ("STM32G0B1RETx", "/dev/ttyACM0", "probe-rs"),
    "at32f405": ("AT32F405RCT7", "/dev/ttyACM0", "probe-rs"),
    "py32f030": ("PY32F030x8", "/dev/ttyUSB0", "probe-rs"),
    "esp32": ("esp32", "/dev/ttyUSB0", "espflash-rts"),
    "esp32c3": ("esp32c3", "/dev/ttyACM0", "espflash-usb"),
}


def main():
    board, elf = sys.argv[1], sys.argv[2]
    which = sys.argv[3] if len(sys.argv) > 3 else "demo"
    chip, port, how = BOARDS[board]
    port = sys.argv[4] if len(sys.argv) > 4 else port
    if which == "demo":
        keys = DEMO + (list("tt") if board == "esp32c3" else [])
    elif which == "arm":
        keys = ARM
    else:
        keys = [k for k in open(which, encoding="utf-8").read() if not k.isspace()]

    run = lambda *a: subprocess.run(list(a), check=True, capture_output=True)
    if how == "probe-rs":
        run("probe-rs", "download", "--chip", chip, elf)
        s = serial.Serial(port, 115200, timeout=0.1)
        s.reset_input_buffer()
        run("probe-rs", "reset", "--chip", chip)
    elif how == "espflash-rts":
        run("espflash", "flash", "--chip", chip, "--port", port, elf)
        s = serial.Serial(port, 115200, timeout=0.1)
        # EN by RTS, as board_check.py
        s.dtr = False
        s.rts = True
        time.sleep(0.1)
        s.rts = False
    else:
        # the C3's own USB: open after the reset; its start passes unseen,
        # its high-water is kept in the lines after
        run("espflash", "flash", "--chip", chip, "--port", port, elf)
        run("espflash", "reset", "--chip", chip, "--port", port)
        time.sleep(2)
        s = serial.Serial(port, 115200, timeout=0.1)

    out = b""

    def until(n, timeout):
        nonlocal out
        end = time.time() + timeout
        while time.time() < end:
            out += s.read(65536)
            if re.search(rb"done %d [^\n]*us" % n, out):
                return True
        return False

    if how != "espflash-usb" and not until(0, 15):
        sys.exit(f"board_bench.py: no 'done 0' from the board\n{out[-400:].decode(errors='replace')}")
    # the board may still start (the touch controller): a second
    time.sleep(1)
    out += s.read(65536)
    for i, k in enumerate(keys, 1):
        s.write(k.encode())
        if not until(i, 60):
            sys.exit(f"board_bench.py: no 'done {i}' after {k!r}\n{out[-400:].decode(errors='replace')}")
    text = out.decode(errors="replace")
    open(elf + ".log", "w", encoding="utf-8").write(text)

    def most(pattern):
        v = [int(x) for x in re.findall(pattern, text)]
        return max(v) if v else None

    used, menu, size = most(r"stack used: (\d+) bytes"), most(r"menu stack: (\d+) bytes"), most(r"Menu (\d+) bytes")
    print(f"board_bench.py: {board}, {len(keys)} keys")
    print(f"  the firmware's stack: {used} bytes")
    print(f"  the menu's stack: {menu} bytes")
    print(f"  Menu: {size} bytes")
    # the line where the menu's stack is deepest first
    deepest, last = None, -1
    for m in re.finditer(r"menu stack: (\d+) bytes\s*\ndone (\d+) ([^:]*):", text):
        if int(m.group(1)) > last:
            deepest, last = f"{m.group(3)} (line {m.group(2)})", int(m.group(1))
    print(f"  deepest at: {deepest}")


if __name__ == "__main__":
    main()
