#!/bin/sh
# Load a test program into the GoRV32 through openocd (a CMSIS-DAP probe on
# JTAG), run it, and dump its results.  The bitstream already in the FPGA.
#   run.sh ELF PROG RESULTS SECONDS OUT.bin
# e.g. run.sh btestx-ext.elf 0x40000000 0x40003000 90 results/x-ext-1.bin
# btest-* take about 60 s, btest16-* and btestx-* 40 to 90 s; speed-* 1 s.
set -e
O=${OPENOCD:-/opt/xpack-openocd-0.12.0-4/bin/openocd}
CFG=${RV_CFG:-$HOME/src/clut-dma/fpga/tang_nano_20k_riscv/rv.cfg}
$O -f "$CFG" -c "init; halt; load_image $1; verify_image $1; mww $3 0 4; \
  resume $2; sleep $(($4 * 1000)); halt; dump_image $5 $3 1556; shutdown" 2>&1 | grep -E "^diff|Error" || true
python3 "$(dirname "$0")/show.py" "$5"
