#!/bin/sh
# Load a test program into the GoRV32 with openocd (a CMSIS-DAP probe on
# JTAG), run it, and dump its results. The bitstream is already in the FPGA.
#   run.sh PROGRAM.elf OUT [RUNS]     results in OUT-1.bin, OUT-2.bin, ...
# Before and after each run the program in RAM is compared with the ELF.
# OPENOCD: the openocd to use. SECONDS_RUN: how long a run gets, default 4; at
# 24 MHz the test of 16 KiB takes 1.5 s, of 32 KiB 3 s, at 12 MHz twice that.
O=${OPENOCD:-openocd}
D=$(dirname "$0")
ELF=$1; OUT=$2; RUNS=${3:-1}; T=${SECONDS_RUN:-4}
PROG=0x$(od -An -tx4 -j24 -N4 "$ELF" | tr -d ' ')   # the entry point
RES=$(printf '0x%x' $((PROG + 0x3000)))
cmds="init"; files=
i=1
while [ $i -le "$RUNS" ]; do
  rm -f "$OUT-$i.bin"
  cmds="$cmds; halt; load_image $ELF; verify_image $ELF; mww $RES 0; resume $PROG; \
    sleep $((T * 1000)); halt; verify_image $ELF; dump_image $OUT-$i.bin $RES 1880"
  files="$files $OUT-$i.bin"
  i=$((i + 1))
done
"$O" -f "$D/rv.cfg" -c "$cmds; shutdown" > "$OUT.log" 2>&1 || { tail -n 15 "$OUT.log"; exit 1; }
rm -f "$OUT.log"
python3 "$D/show.py" $files
