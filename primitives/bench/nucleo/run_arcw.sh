#!/bin/sh
# run_arcw.sh: the arc replaced, minimal-draw's arc before (../arc_old.rs)
# and after, at 8 and 4 bpp (arcw_bench.c), on the Nucleo-G0B1RE; the Rust
# at opt-level s, in flash; the harness of board/ at -O2.
set -e
cd "$(dirname "$0")"
G=board; O=obj; mkdir -p $O
CF="-mcpu=cortex-m0plus -mthumb -O2 -ffunction-sections -fdata-sections -Wall"
LD="-nostartfiles --specs=nano.specs --specs=nosys.specs -Wl,--gc-sections -Wl,--no-warn-rwx-segments"
arm-none-eabi-gcc $CF -c $G/board.c -o $O/board.o
(cd ../.. && CARGO_PROFILE_RELEASE_OPT_LEVEL=s cargo build -q --release -p primitives-ffi --features levels3 --target thumbv6m-none-eabi)
A=$O/rust-arcw-s.a
cp ../../target/thumbv6m-none-eabi/release/libprimitives_ffi.a $A
echo "opt-level s:"
for var in 0 1 2 3; do
  arm-none-eabi-gcc $CF -fno-tree-loop-distribute-patterns -DVAR=$var -c arcw_bench.c -o $O/arcw_bench.o
  E=$O/arcw-s-$var.elf
  arm-none-eabi-gcc $CF $LD -T $G/g0b1.ld $O/board.o $O/arcw_bench.o $A -o $E 2>/dev/null
  # TIM2 now and then does not count through a run (v[0] 0): again
  for k in 1 2 3 4 5; do
    W=$($G/run.sh $E)
    [ "$(echo $W | cut -d' ' -f5)" != "00000000" ] && break
  done
  python3 show_arcw.py $var $W
done
# the flash of each arc, at both depths: the old arc's functions in
# arcw::old and arcw::draw_row, the new one's in arcw::new and minimal_draw::arc
arm-none-eabi-nm -C -S $E | awk '
  $4 ~ /arcw::old|arcw::draw_row/ {o += strtonum("0x" $2)}
  $4 ~ /arcw::new|minimal_draw::arc::/ {n += strtonum("0x" $2)}
  END {printf "flash, 8 and 4 bpp: the old arc %d bytes, the new %d bytes\n", o, n}'
