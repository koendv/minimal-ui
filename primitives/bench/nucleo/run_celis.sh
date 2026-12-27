#!/bin/sh
# run_celis.sh: the thick line three ways (celis_bench.c) on the Nucleo-G0B1RE; the
# Rust at opt-level s and 3, in flash; the harness of board/ at -O2.
set -e
cd "$(dirname "$0")"
G=board; O=obj; mkdir -p $O
CF="-mcpu=cortex-m0plus -mthumb -O2 -ffunction-sections -fdata-sections -Wall"
LD="-nostartfiles --specs=nano.specs --specs=nosys.specs -Wl,--gc-sections -Wl,--no-warn-rwx-segments"
arm-none-eabi-gcc $CF -c $G/board.c -o $O/board.o
arm-none-eabi-gcc $CF -fno-tree-loop-distribute-patterns -c celis_bench.c -o $O/celis_bench.o
for rl in s 3; do
  (cd ../.. && CARGO_PROFILE_RELEASE_OPT_LEVEL=$rl cargo build -q --release -p primitives-ffi --features levels3 --target thumbv6m-none-eabi)
  A=$O/rust-celis-$rl.a
  cp ../../target/thumbv6m-none-eabi/release/libprimitives_ffi.a $A
  E=$O/celis-$rl.elf
  arm-none-eabi-gcc $CF $LD -T $G/g0b1.ld $O/board.o $O/celis_bench.o $A -o $E 2>&1 | grep -v "GNU-stack\|deprecated" || true
  echo "opt-level $rl: rs_cmp_frame and what it inlines, $(arm-none-eabi-nm -S $E | awk '$4 == "rs_cmp_frame" {print strtonum("0x" $2)}') bytes"
  python3 show_celis.py $($G/run.sh $E)
done
