#!/bin/sh
# run_rbox.sh: the rounded box (trace_bench.c), 3 levels, into a frame
# buffer, on the Nucleo-G0B1RE; WAYS the three ways (trace_bench.c); the Rust at
# opt-level s and 3, in flash; the harness of board/ at -O2.
set -e
cd "$(dirname "$0")"
G=board; O=obj; mkdir -p $O
CF="-mcpu=cortex-m0plus -mthumb -O2 -ffunction-sections -fdata-sections -Wall"
LD="-nostartfiles --specs=nano.specs --specs=nosys.specs -Wl,--gc-sections -Wl,--no-warn-rwx-segments"
arm-none-eabi-gcc $CF -c $G/board.c -o $O/board.o
arm-none-eabi-gcc $CF -fno-tree-loop-distribute-patterns -DWAYS=${WAYS:-0,5,1} -c trace_bench.c -o $O/trace_bench.o
for rl in s 3; do
  (cd ../.. && CARGO_PROFILE_RELEASE_OPT_LEVEL=$rl cargo build -q --release -p primitives-ffi --features levels3 --target thumbv6m-none-eabi)
  A=$O/rust-trace-$rl.a
  cp ../../target/thumbv6m-none-eabi/release/libprimitives_ffi.a $A
  E=$O/trace-$rl.elf
  arm-none-eabi-gcc $CF $LD -T $G/g0b1.ld $O/board.o $O/trace_bench.o $A -o $E
  arm-none-eabi-nm -S --size-sort $E | awk '$4 ~ /trace|Line|Slab/ {printf "  %s %d bytes\n", $4, strtonum("0x" $2)}'
  echo "opt-level $rl:"
  python3 show_trace.py ${WAYS:-0,5,1} $($G/run.sh $E)
done
