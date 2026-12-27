#!/bin/sh
# run_line2.sh: the thick line, the primitives' against minimal-draw's at 8
# and 4 bpp (line2_bench.c), on the Nucleo-G0B1RE; the Rust at opt-level s
# and 3, in flash; the harness of board/ at -O2.
set -e
cd "$(dirname "$0")"
G=board; O=obj; mkdir -p $O
CF="-mcpu=cortex-m0plus -mthumb -O2 -ffunction-sections -fdata-sections -Wall"
LD="-nostartfiles --specs=nano.specs --specs=nosys.specs -Wl,--gc-sections -Wl,--no-warn-rwx-segments"
arm-none-eabi-gcc $CF -c $G/board.c -o $O/board.o
for rl in s 3; do
  (cd ../.. && CARGO_PROFILE_RELEASE_OPT_LEVEL=$rl cargo build -q --release -p primitives-ffi --features levels3 --target thumbv6m-none-eabi)
  A=$O/rust-line2-$rl.a
  cp ../../target/thumbv6m-none-eabi/release/libprimitives_ffi.a $A
  echo "opt-level $rl:"
  for var in 0 1 2; do
    arm-none-eabi-gcc $CF -fno-tree-loop-distribute-patterns -DVAR=$var -c line2_bench.c -o $O/line2_bench.o
    E=$O/line2-$rl-$var.elf
    arm-none-eabi-gcc $CF $LD -T $G/g0b1.ld $O/board.o $O/line2_bench.o $A -o $E
    python3 show_line2.py $var $($G/run.sh $E)
  done
  arm-none-eabi-nm -C -S --size-sort $O/line2-$rl-0.elf | awk '$4 ~ /line_old|primitives::line/ {printf "  primitives: %s %d bytes\n", $4, strtonum("0x" $2)}'
  arm-none-eabi-nm -C -S --size-sort $O/line2-$rl-1.elf | awk '$4 ~ /line_new|minimal_draw::line/ {printf "  minimal-draw: %s %d bytes\n", $4, strtonum("0x" $2)}'
done
