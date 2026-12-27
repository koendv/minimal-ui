#!/bin/sh
# run_ring.sh: the ring bench on the Nucleo-G0B1RE, the Rust ring (../..) at
# opt-level s and 3, at 15 levels and at 3, the row split into its parts;
# the code in flash (2 wait states, prefetch and instruction cache on). The
# harness of ../../g0b1 (board.c, g0b1.ld, run.sh) at -O2.
set -e
cd "$(dirname "$0")"
G=board; O=obj; mkdir -p $O
CF="-mcpu=cortex-m0plus -mthumb -O2 -ffunction-sections -fdata-sections -Wall"
LD="-nostartfiles --specs=nano.specs --specs=nosys.specs -Wl,--gc-sections -Wl,--no-warn-rwx-segments"
arm-none-eabi-gcc $CF -c $G/board.c -o $O/board.o
arm-none-eabi-gcc $CF -fno-tree-loop-distribute-patterns -c ring_bench.c -o $O/bench.o
for L in 15 3; do
  F=; [ $L = 3 ] && F="--features levels3"
  for rl in s 3; do
    (cd ../.. && CARGO_PROFILE_RELEASE_OPT_LEVEL=$rl cargo build -q --release -p primitives-ffi $F --target thumbv6m-none-eabi)
    A=$O/rust-$L-$rl.a
    cp ../../target/thumbv6m-none-eabi/release/libprimitives_ffi.a $A
    E=$O/ring-$L-$rl.elf
    arm-none-eabi-gcc $CF $LD -T $G/g0b1.ld $O/board.o $O/bench.o $A -o $E
    echo "levels $L, opt-level $rl:"
    python3 show_ring.py $($G/run.sh $E)
  done
done
