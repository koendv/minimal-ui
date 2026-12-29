#!/bin/sh
# Build the test programs with xPack's riscv-none-elf-gcc. RISCV: its bin
# directory. The name of a program is the RAM it tests:
#   btest-32k-upper, -lower: half of the 32 KiB On-Chip RAM, 16 KiB
#   btest-64k-upper, -lower: half of the 64 KiB On-Chip RAM, 32 KiB
#   btest-ext:               the block RAM on the AHB slave port, 16 KiB
#   sweep-onchip, sweep-ext: the smallest loops, 16 KiB
#   speed-onchip, speed-ext: cycles of plain loads and stores
# The program is in the other half: at PROG its code, at PROG + 0x3000 the
# results, below PROG + 0x4000 the stack.
set -e
R=${RISCV:-/opt/xpack-riscv-none-elf-gcc-15.2.0-1/bin}
cd "$(dirname "$0")"
cc() { # name source PROG TEST SIZE
  "$R/riscv-none-elf-gcc" -march=rv32imc_zicsr -mabi=ilp32 -O2 -Wall -nostdlib -nostartfiles \
    -ffreestanding -fno-builtin -DTEST=$4 -DSIZE=$5 "-DRESULTS=($3+0x3000)" "-DSTACK_TOP=($3+0x4000)" \
    -Wl,--defsym=PROG=$3 -T link.ld start.S $2 -o $1.elf
}
cc btest-32k-upper btest.c 0x40000000 0x40004000 0x4000
cc btest-32k-lower btest.c 0x40004000 0x40000000 0x4000
cc btest-64k-upper btest.c 0x40000000 0x40008000 0x8000
cc btest-64k-lower btest.c 0x40008000 0x40000000 0x8000
cc btest-ext       btest.c 0x40000000 0xE8000000 0x4000
cc sweep-onchip    sweep.c 0x40000000 0x40004000 0x4000
cc sweep-ext       sweep.c 0x40000000 0xE8000000 0x4000
cc speed-onchip    speed.c 0x40000000 0x40004000 0x4000
cc speed-ext       speed.c 0x40000000 0xE8000000 0x4000
