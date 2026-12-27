#!/bin/sh
# run_ink.sh: minimal-draw's writes (ink_bench.c, ../ink_cases.rs) into a
# frame of 240 x 240 on the Nucleo-G0B1RE; the Rust at opt-level s and 3,
# in flash; the harness of board/ at -O2.
set -e
cd "$(dirname "$0")"
G=board; O=obj; mkdir -p $O
CF="-mcpu=cortex-m0plus -mthumb -O2 -ffunction-sections -fdata-sections -Wall"
LD="-nostartfiles --specs=nano.specs --specs=nosys.specs -Wl,--gc-sections -Wl,--no-warn-rwx-segments"
arm-none-eabi-gcc $CF -c $G/board.c -o $O/board.o
arm-none-eabi-gcc $CF -fno-tree-loop-distribute-patterns -c ink_bench.c -o $O/ink_bench.o
for rl in s 3; do
  (cd ../.. && CARGO_PROFILE_RELEASE_OPT_LEVEL=$rl cargo build -q --release -p primitives-ffi --features levels3 --target thumbv6m-none-eabi)
  A=$O/rust-ink-$rl.a
  cp ../../target/thumbv6m-none-eabi/release/libprimitives_ffi.a $A
  E=$O/ink-$rl.elf
  arm-none-eabi-gcc $CF $LD -T $G/g0b1.ld $O/board.o $O/ink_bench.o $A -o $E
  arm-none-eabi-nm -C -S --size-sort $E | awk '$4 ~ /ink::/ {printf "  %s %d bytes\n", $4, strtonum("0x" $2)}'
  echo "opt-level $rl:"
  python3 show_ink.py $($G/run.sh $E)
done
