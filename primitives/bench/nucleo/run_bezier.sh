#!/bin/sh
# run_bezier.sh: the quadratic Bézier at i128, i64 and i32 (bezier_bench.c) on the
# Nucleo-G0B1RE; the Rust at opt-level s and 3, in flash; the harness of
# ../../../g0b1 at -O2.
set -e
cd "$(dirname "$0")"
G=board; O=obj; mkdir -p $O
CF="-mcpu=cortex-m0plus -mthumb -O2 -ffunction-sections -fdata-sections -Wall"
LD="-nostartfiles --specs=nano.specs --specs=nosys.specs -Wl,--gc-sections -Wl,--no-warn-rwx-segments"
arm-none-eabi-gcc $CF -c $G/board.c -o $O/board.o
arm-none-eabi-gcc $CF -fno-tree-loop-distribute-patterns -c bezier_bench.c -o $O/bezier_bench.o
for rl in s 3; do
  (cd ../.. && CARGO_PROFILE_RELEASE_OPT_LEVEL=$rl cargo build -q --release -p primitives-ffi --features levels3 --target thumbv6m-none-eabi)
  A=$O/rust-bezier-$rl.a
  cp ../../target/thumbv6m-none-eabi/release/libprimitives_ffi.a $A
  E=$O/bezier-$rl.elf
  arm-none-eabi-gcc $CF $LD -T $G/g0b1.ld $O/board.o $O/bezier_bench.o $A -o $E 2>&1 | grep -v "GNU-stack\|deprecated" || true
  echo "opt-level $rl: code $(arm-none-eabi-size -A $E | awk '$1 == ".text" {print $2}') bytes of .text in all"
  python3 show_bezier.py $($G/run.sh $E)
done
