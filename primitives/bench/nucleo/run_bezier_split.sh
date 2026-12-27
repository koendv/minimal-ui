#!/bin/sh
# run_bezier_split.sh: the split of the i32 Bézier (bezier_split_bench.c) on the
# Nucleo-G0B1RE, the Rust at opt-level s and 3, in flash.
set -e
cd "$(dirname "$0")"
G=board; O=obj; mkdir -p $O
CF="-mcpu=cortex-m0plus -mthumb -O2 -ffunction-sections -fdata-sections -Wall"
LD="-nostartfiles --specs=nano.specs --specs=nosys.specs -Wl,--gc-sections -Wl,--no-warn-rwx-segments"
arm-none-eabi-gcc $CF -c $G/board.c -o $O/board.o
arm-none-eabi-gcc $CF -fno-tree-loop-distribute-patterns -c bezier_split_bench.c -o $O/split_bench.o
export CHORDS="$(cd ../.. && cargo test -q --release --test bezier_split -- --nocapture 2>/dev/null | grep '^chords:' | cut -d: -f2)"
for rl in s 3; do
  (cd ../.. && CARGO_PROFILE_RELEASE_OPT_LEVEL=$rl cargo build -q --release -p primitives-ffi --features levels3 --target thumbv6m-none-eabi)
  A=$O/rust-split-$rl.a
  cp ../../target/thumbv6m-none-eabi/release/libprimitives_ffi.a $A
  E=$O/split-$rl.elf
  arm-none-eabi-gcc $CF $LD -T $G/g0b1.ld $O/board.o $O/split_bench.o $A -o $E 2>&1 | grep -v "GNU-stack\|deprecated" || true
  echo "opt-level $rl:"
  python3 show_bezier_split.py $($G/run.sh $E)
done
