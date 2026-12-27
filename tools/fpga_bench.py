#!/usr/bin/env python3
# SPDX-License-Identifier: MIT-0
# Copyright (c) 2026 Koen De Vleeschauwer
"""The menu on the Tang Nano 20K builds of clut-dma (boards/tang_nano_20k):
load an ELF into the soft core with openocd, send the keys on the console,
each after the "done" of the one before, print the lines.

usage: fpga_bench.py m1|rv ELF [KEYS]
The keys, one character each (n p s u d h: next, prev, select, up, down,
home), by default nnpphnnh; each answered by "done N K: US us". The console:
/dev/ttyUSB1 (the board's USB serial), 115200 baud. openocd and the
configuration of clut-dma: CLUT_DMA, a checkout of
https://github.com/koendv/clut-dma (default ~/src/clut-dma), OPENOCD.
"""
import os, serial, subprocess, sys, time

arch, elf = sys.argv[1], sys.argv[2]
keys = sys.argv[3] if len(sys.argv) > 3 else "nnpphnnh"
clut_dma = os.environ.get("CLUT_DMA", os.path.expanduser("~/src/clut-dma"))
openocd = os.environ.get("OPENOCD", "/opt/xpack-openocd-0.12.0-4/bin/openocd")
cfg, run = {"m1": ("fpga/tang_nano_20k_arm/m1.cfg", "m1_run"), "rv": ("fpga/tang_nano_20k_riscv_fbmem/rv.cfg", "rv_run")}[arch]
s = serial.Serial("/dev/ttyUSB1", 115200, timeout=0.2)
# drained until quiet: the firmware of a run cut short may still be
# printing, and its rest would start the output of this run
while s.read(10000):
    pass
s.reset_input_buffer()
subprocess.run([openocd, "-f", os.path.join(clut_dma, cfg), "-c", f"init; {run} {{{elf}}}; shutdown"], check=True, capture_output=True)


# 120 s a key: the PNM of key i, 240 x 240, takes some 32 s at 115200 baud
# (a braille screen under 1 s); a shorter wait cuts the PNM short
def until_done(t=120):
    out, end = b"", time.time() + t
    while time.time() < end:
        out += s.read(1000)
        if b"done" in out and out.rstrip().endswith(b"us"):
            break
    return out.decode(errors="replace").replace("\r", "")


print(until_done(8), end="")
for k in keys:
    time.sleep(0.3)
    s.write(k.encode())
    print(until_done(), end="")
