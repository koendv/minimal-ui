#!/usr/bin/env python3
# SPDX-License-Identifier: MIT-0
# Copyright (c) 2026 Koen De Vleeschauwer
"""The pixels on the wire of the Tang Nano 20K (boards/tang_nano_20k)
against the PC's (minimal-ui-demo/examples/wire.rs), key by key, as
docs/measuring.md says.

usage: fpga_wire.py m1|rv ELF REFDIR OUTDIR KEYS

The firmware loaded into the soft core with openocd and verified: a byte
the Cortex-M1's DTCM wrote wrong written again with mwb, verified again;
then run. Per key: clut-dma's sigrok/capture.sh armed (100 MHz, 20 M
samples, trigger CS=f), the key sent on the console, its "done" line
awaited, the capture decoded by sigrok/decode.sh into OUTDIR/NN-k.txt and
compared with REFDIR/NN-k.txt, the dump of wire.rs for the same keys (the
first key a whole screen, h, aligns the two). The capture of a key that
differs kept as OUTDIR/NN-k.sr. A key whose reference is empty is sent
without a capture. REFDIR "-": no capture at all, the "done" lines only,
for the times with the image verified (the keys of fpga_bench.py).

openocd's verify_image has no working area here: it compares by reading,
prints "diff N address A. Was X instead of Y" for a wrong byte, and no
"verified" line when all are right.

The console: /dev/ttyUSB1, 115200 baud. The DSLogic Plus on SCK, SDA, DC,
CS, RES (clut-dma's sigrok/README.md). clut-dma: CLUT_DMA (default
~/src/clut-dma), its openocd configuration and sigrok/; OPENOCD.
"""
import os, re, serial, subprocess, sys, time

arch, elf, ref, out, keys = sys.argv[1:6]
clut_dma = os.environ.get("CLUT_DMA", os.path.expanduser("~/src/clut-dma"))
openocd = os.environ.get("OPENOCD", "/opt/xpack-openocd-0.12.0-4/bin/openocd")
cfg = {"m1": "fpga/tang_nano_20k_arm/m1.cfg", "rv": "fpga/tang_nano_20k_riscv_fbmem/rv.cfg"}[arch]
sigrok = os.path.join(clut_dma, "sigrok")
halt = "reset halt" if arch == "m1" else "halt"
run = "reset run" if arch == "m1" else "resume 0x40000000"


def ocd(cmds):
    r = subprocess.run([openocd, "-f", os.path.join(clut_dma, cfg), "-c", f"init; {cmds}; shutdown"], capture_output=True, text=True)
    return r.stdout + r.stderr


s = serial.Serial("/dev/ttyUSB1", 115200, timeout=0.2)
# drained until quiet: a run cut short may still be printing
while s.read(10000):
    pass
s.reset_input_buffer()

log = ocd(f"{halt}; load_image {{{elf}}}; verify_image {{{elf}}}")
for attempt in range(5):
    other = [l for l in log.splitlines() if l.startswith("Error") and "No working memory" not in l and "checksum mismatch" not in l]
    if other:
        sys.exit(log + "\nfpga_wire: openocd failed")
    bad = re.findall(r"diff \d+ address (0x[0-9a-f]+)\. Was 0x[0-9a-f]+ instead of (0x[0-9a-f]+)", log)
    if not bad:
        break
    print("verify: written again", ", ".join(f"{a} {v}" for a, v in bad))
    log = ocd(f"{halt}; " + "; ".join(f"mwb {a} {v}" for a, v in bad) + f"; verify_image {{{elf}}}")
else:
    sys.exit("fpga_wire: the image not verified after five writes")
print("verified")
ocd(f"halt; {run}" if arch == "rv" else run)


def until_done(t=30):
    o, end = b"", time.time() + t
    while time.time() < end:
        o += s.read(1000)
        if b"done" in o and o.rstrip().endswith(b"us"):
            break
    return o.decode(errors="replace").replace("\r", "")


print(until_done(8), end="")
if ref != "-":
    os.makedirs(out, exist_ok=True)
same = 0
for i, k in enumerate(keys, 1):
    name = f"{i:02d}-{k}"
    if ref == "-":
        time.sleep(0.3)
        s.write(k.encode())
        print(until_done().strip())
        continue
    want = open(os.path.join(ref, name + ".txt")).read()
    if not want.strip():
        s.write(k.encode())
        print(name, "no traffic;", until_done().strip())
        same += 1
        continue
    sr = os.path.join(out, name + ".sr")
    cap = subprocess.Popen(["sh", os.path.join(sigrok, "capture.sh"), sr, "100MHz", "20000000", "CS=f"], stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
    # the analyzer loads its FPGA before it is armed
    time.sleep(4)
    s.write(k.encode())
    line = until_done().strip()
    try:
        cap.wait(30)
    except subprocess.TimeoutExpired:
        cap.kill()
        print(name, "no trigger;", line)
        continue
    got = subprocess.run(["sh", os.path.join(sigrok, "decode.sh"), sr], capture_output=True, text=True).stdout
    open(os.path.join(out, name + ".txt"), "w").write(got)
    if got == want:
        same += 1
        os.remove(sr)
        print(name, "same;", line)
    else:
        print(name, f"DIFFERENT, {len(got.splitlines())} lines against {len(want.splitlines())};", line)
if ref != "-":
    print(f"{same} of {len(keys)} keys the same")
