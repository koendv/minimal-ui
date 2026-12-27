#!/bin/sh
# run_text.sh: text, minimal-ui's Canvas at 2 bpp against minimal-draw's at 8
# and 4 bpp (text_bench.c), on the Nucleo-G0B1RE; the Rust at opt-level s
# and 3, in flash; the harness of board/ at -O2.
set -e
cd "$(dirname "$0")"
G=board; O=obj; mkdir -p $O
CF="-mcpu=cortex-m0plus -mthumb -O2 -ffunction-sections -fdata-sections -Wall"
LD="-nostartfiles --specs=nano.specs --specs=nosys.specs -Wl,--gc-sections -Wl,--no-warn-rwx-segments"
arm-none-eabi-gcc $CF -c $G/board.c -o $O/board.o
for rl in s 3; do
  (cd ../.. && CARGO_PROFILE_RELEASE_OPT_LEVEL=$rl cargo build -q --release -p primitives-ffi --features levels3 --target thumbv6m-none-eabi)
  A=$O/rust-text-$rl.a
  cp ../../target/thumbv6m-none-eabi/release/libprimitives_ffi.a $A
  echo "opt-level $rl:"
  for var in 0 1 2; do
    arm-none-eabi-gcc $CF -fno-tree-loop-distribute-patterns -DVAR=$var -c text_bench.c -o $O/text_bench.o
    E=$O/text-$rl-$var.elf
    arm-none-eabi-gcc $CF $LD -T $G/g0b1.ld $O/board.o $O/text_bench.o $A -o $E
    # TIM2 now and then does not count through a run (v[0] 0): again
    for k in 1 2 3 4 5; do
      W=$($G/run.sh $E)
      [ "$(echo $W | cut -d' ' -f5)" != "00000000" ] && break
    done
    python3 show_text.py $var $W
  done
  arm-none-eabi-nm -C -S --size-sort $O/text-$rl-0.elf | awk '$4 ~ /text::old|minimal_ui::canvas|minimal_ui::font/ {printf "  canvas: %s %d bytes\n", $4, strtonum("0x" $2)}'
  arm-none-eabi-nm -C -S --size-sort $O/text-$rl-1.elf | awk '$4 ~ /text::new|minimal_draw::text|minimal_draw::font/ {printf "  minimal-draw: %s %d bytes\n", $4, strtonum("0x" $2)}'
done
