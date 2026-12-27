#!/bin/sh
# The test programs for the GoRV32, built with xPack's riscv-none-elf-gcc.
#   btest-lo, btest-hi: 32 KiB tested, the 64 KiB On-Chip RAM's upper and lower half
#   btest16-lo, -hi:    16 KiB tested, the 32 KiB On-Chip RAM's upper and lower half
#   btestx-ext:         16 KiB tested on the RAM on the AHB slave port, 0xE8000000 (designs/bareext)
#   btestx-onchip:      the same program on the On-Chip RAM, 0x40004000, the control
#   speed-ext, -onchip: cycles of plain loads and stores on each
# PROG the program's address, TEST the region, RESULTS the results, STACK_TOP the stack.
set -e
R=${RISCV:-/opt/xpack-riscv-none-elf-gcc-15.2.0-1/bin}
cd "$(dirname "$0")"
cc() { # name source PROG TEST RESULTS STACK_TOP
  $R/riscv-none-elf-gcc -march=rv32imc_zicsr -mabi=ilp32 -O2 -nostdlib -nostartfiles \
    -ffreestanding -fno-builtin -DPROG=$3 -DTEST=$4 -DRESULTS=$5 -DSTACK_TOP=$6 \
    -Wl,--defsym=PROG=$3 -T link.ld start.S $2 -o $1.elf
}
cc btest-lo      btest.c   0x40000000 0x40008000 0x40007000 0x40008000
cc btest-hi      btest.c   0x40008000 0x40000000 0x4000F000 0x40010000
cc btest16-lo    btest16.c 0x40000000 0x40004000 0x40003000 0x40004000
cc btest16-hi    btest16.c 0x40004000 0x40000000 0x40007000 0x40008000
cc btestx-ext    btestx.c  0x40000000 0xE8000000 0x40003000 0x40003F00
cc btestx-onchip btestx.c  0x40000000 0x40004000 0x40003000 0x40003F00
cc speed-ext     speed.c   0x40000000 0xE8000000 0x40003000 0x40003F00
cc speed-onchip  speed.c   0x40000000 0x40004000 0x40003000 0x40003F00
