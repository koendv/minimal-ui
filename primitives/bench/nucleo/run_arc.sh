#!/bin/sh
# run_arc.sh: the arc, the primitives' ring and dial against minimal-draw's
# at 8 and 4 bpp (arc_bench.c), on the Nucleo-G0B1RE; the Rust at opt-level
# s and 3, in flash; the harness of board/ at -O2.
set -e
cd "$(dirname "$0")"
G=board; O=obj; mkdir -p $O
CF="-mcpu=cortex-m0plus -mthumb -O2 -ffunction-sections -fdata-sections -Wall"
LD="-nostartfiles --specs=nano.specs --specs=nosys.specs -Wl,--gc-sections -Wl,--no-warn-rwx-segments"
arm-none-eabi-gcc $CF -c $G/board.c -o $O/board.o
for rl in s 3; do
  (cd ../.. && CARGO_PROFILE_RELEASE_OPT_LEVEL=$rl cargo build -q --release -p primitives-ffi --features levels3 --target thumbv6m-none-eabi)
  A=$O/rust-arc-$rl.a
  cp ../../target/thumbv6m-none-eabi/release/libprimitives_ffi.a $A
  echo "opt-level $rl:"
  for var in 0 1 2; do
    arm-none-eabi-gcc $CF -fno-tree-loop-distribute-patterns -DVAR=$var -c arc_bench.c -o $O/arc_bench.o
    E=$O/arc-$rl-$var.elf
    arm-none-eabi-gcc $CF $LD -T $G/g0b1.ld $O/board.o $O/arc_bench.o $A -o $E
    # TIM2 now and then does not count through a run (v[0] 0): again
    for k in 1 2 3 4 5; do
      W=$($G/run.sh $E)
      [ "$(echo $W | cut -d' ' -f5)" != "00000000" ] && break
    done
    python3 show_arc.py $var $W
  done
  arm-none-eabi-nm -C -S --size-sort $O/arc-$rl-0.elf | awk '$4 ~ /arc::old|WuRing|primitives::dial/ {printf "  primitives: %s %d bytes\n", $4, strtonum("0x" $2)}'
  arm-none-eabi-nm -C -S --size-sort $O/arc-$rl-1.elf | awk '$4 ~ /arc::new|minimal_draw::arc/ {printf "  minimal-draw: %s %d bytes\n", $4, strtonum("0x" $2)}'
done
