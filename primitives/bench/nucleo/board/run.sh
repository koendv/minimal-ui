#!/bin/sh
# run.sh ELF: flash the Nucleo-G0B1RE, run, print `bench` as 36 words
# (magic, done, sysclk, stack, v[0..31]) once done.
set -e
E=$1; C=STM32G0B1RETx
# the ST-LINK of the Nucleo, not an ESP JTAG beside it
P="--probe 0483:374b"
A=0x$(arm-none-eabi-nm $E | awk '$3 == "bench" {print $1}')
probe-rs download $P --chip $C $E >/dev/null 2>&1
probe-rs reset $P --chip $C >/dev/null 2>&1
for i in $(seq 1 50); do
  R=$(probe-rs read $P --chip $C b32 $A 36 2>/dev/null | tr ' ' '\n' | grep -v ':$' | tr '\n' ' ')
  set -- $R
  [ "$2" = "00000001" ] && { echo $R; exit 0; }
done
echo "not done"; exit 1
