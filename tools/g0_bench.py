#!/usr/bin/env python3
# SPDX-License-Identifier: MIT-0
# Copyright (c) 2026 Koen De Vleeschauwer
"""The times of the menu on the Nucleo-G0B1RE: flash an ELF (built with
--features bench), reset, send the keys on the console, print the lines.

usage: g0_bench.py ELF [KEYS]
The keys, a character each, by default nnpph1nnh; each answered by
"done N K: US us". The console:
/dev/ttyACM0 (the ST-LINK's virtual serial port), 115200 baud.
"""
import serial, subprocess, sys, time

elf = sys.argv[1]
keys = sys.argv[2] if len(sys.argv) > 2 else "nnpph1nnh"
subprocess.run(["probe-rs", "download", "--chip", "STM32G0B1RETx", elf], check=True, capture_output=True)
s = serial.Serial("/dev/ttyACM0", 115200, timeout=0.2)
s.reset_input_buffer()
subprocess.run(["probe-rs", "reset", "--chip", "STM32G0B1RETx"], check=True, capture_output=True)


def until_done(t=5):
    out, end = b"", time.time() + t
    while time.time() < end:
        out += s.read(1000)
        if b"done" in out and out.rstrip().endswith(b"us"):
            break
    return out.decode(errors="replace")


print(until_done(8), end="")
for k in keys:
    time.sleep(0.3)
    s.write(k.encode())
    print(until_done(), end="")
