# GoRV32: a store to the On-Chip RAM clears bits of the word stored before it

A loop that stores words from high to low addresses in the On-Chip RAM of the
Gowin GoRV32 corrupts them: some bits that were written as 1 read as 0. The
same loop on a block RAM on the AHB slave port of the same GoRV32, in the same
bitstream, has no errors. No read is needed:

```
1:  mul  a4, a5, a6      # the value: from the address and a seed
    xor  a4, a4, a0
    sw   a4, 0(a5)
    addi a5, a5, -4
    bgeu a5, t1, 1b
```

| this loop, 24,576 words stored | wrong words |
|---|---|
| On-Chip RAM, 0x40004000 | 613 and 626, two runs |
| block RAM on the AHB slave port, 0xE8000000 | 0 |

**Expected:** every word reads as it was written.

**Actual:** about 2.5 % of the words have lost one or more bits.

**Impact:** compiled C code can contain such a loop, for example a copy or a
fill from the end to the start. Whether it fails depends on the instructions in
the loop, so a program can start to fail after an unrelated change.

## Setup

- Sipeed Tang Nano 20K, GW2AR-LV18QN88C8/I7. One board tested.
- Gowin EDA V1.9.12.04 (89079), Linux; Gowin_GoRV32 1.0.
- GoRV32 at 24 MHz, from the rPLL; one design at 12 MHz. No setup or hold violations in any design;
  Fmax of the GoRV32's clock 29.2 to 31.3 MHz. The timing reports are included.
- A CMSIS-DAP probe on the JTAG pins of the GoRV32: TCK 73, TMS 74, TDI 75,
  TDO 76. OpenOCD 0.12.0.

## Reproduce

The zip has the bitstream and the test programs. With openFPGALoader, openocd
and python3 on the PATH, in this directory:

```
openFPGALoader -b tangnano20k designs/bareext/impl/pnr/bareext.fs
sh prog/run.sh prog/sweep-ext.elf    ext       # block RAM: 0 wrong
sh prog/run.sh prog/sweep-onchip.elf onchip    # On-Chip RAM: wrong words
```

`run.sh` loads the program over JTAG, compares it with the ELF before and
after the run, and reads the results. A run takes a few seconds.
`sh prog/run_all.sh` repeats all the measurements below.

## The smallest loops: sweep

`prog/sweep.c`: the loop above in 128 variants, 24,576 words stored in each.
Stores down or up; with or without a read of the word right after its store;
the store instruction halfway or at the start of a 32-bit word of the program;
0 to 15 nops before the next store. The program itself also runs from the
On-Chip RAM. Wrong words in the first run of `bareext`:

| loop | 0 nops | 1 | 2 | 3 | 4 to 15 |
|---|---|---|---|---|---|
| down, store | 613 | 0 | 0 | 0 | 0 |
| down, store, aligned | 606 | 0 | 0 | 0 | 0 |
| down, store and read | 0 | 0 | 581 | 857 | 847 to 976 |
| down, store and read, aligned | 0 | 0 | 0 | 0 | 0 |
| up, all four | 0 | 0 | 0 | 0 | 0 |

**The same 16 variants fail, and the same 112 do not, in all five designs with
a GoRV32**: 32 and 64 KiB, all ports or UART1 only, 24 and 12 MHz.

In these 10 runs, 131,137 wrong words:

- All have address bit 2 set.
- Every wrong bit is a 1 that reads as 0: 139,365 bits. No 0 reads as 1.
- The next store goes to the word below, where only address bit 2 differs.
  That word has a 0 at 133,328 of the 139,365 lost bits, 96 %. By chance this
  would be about half.

So it looks as if a store sometimes also clears bits in the word stored just
before it, where the new data is 0. This is an interpretation of the data; the
source of the IP is encrypted.

## A larger test: btest

`prog/btest.c`, six seeds. For each seed, seven passes over the region:

| pass | stores |
|---|---|
| 0, 1 | bytes, ascending, then descending |
| 2, 3 | halfwords, ascending, then descending |
| 4, 5 | words, ascending, then descending |
| 6 | words, then one nibble of each byte changed, ascending |

The values are computed from the address and the seed. Each store is read back
at once, and the whole region again after the pass. The program runs from the
half of the On-Chip RAM that is not tested; its results and stack are there too.

### Results

Wrong bytes in a run, the lowest and highest of 5 runs. The number varies a
few percent from run to run:

| design | On-Chip RAM | ports of the GoRV32 | region tested | wrong bytes |
|---|---|---|---|---|
| `bareext` | 32 KiB | all; block RAM on the AHB slave port | the block RAM, 16 KiB | 0 |
| | | | On-Chip RAM, upper 16 KiB | 559 to 574 |
| `bareext12` | as `bareext`, at 12 MHz | | the block RAM, 16 KiB, 2 runs | 0 |
| | | | On-Chip RAM, upper 16 KiB | 527 to 558 |
| `bare32` | 32 KiB | all, tied off | upper 16 KiB | 1,244 to 1,262 |
| | | | lower 16 KiB | 894 to 912 |
| `baremin` | 32 KiB | UART1 only | upper 16 KiB | 796 to 830 |
| | | | lower 16 KiB | 862 to 886 |
| `bare64` | 64 KiB | all, tied off | upper 32 KiB | 1,870 to 1,932 |
| | | | lower 32 KiB | 2,738 to 2,801 |

The block RAM alone, without a CPU (`cpuless`): passes 0 to 5 by a state
machine at 27 MHz, 16 KiB, 1,048 rounds, no errors.

Half the clock gives nearly the same number of errors, mostly at the same
addresses. The bitstreams of `bareext` and `bareext12` have the same placement
and routing, and differ only in the PLL. So this is not a setup time problem.

In the 40 runs with errors, 48,124 wrong bytes:

- Every wrong bit is a 1 that reads as 0: 49,117 bits. No 0 reads as 1.
- No read right after a store is wrong.
- A second read of a wrong byte always gives the same wrong value.
- All errors are in passes 3 and 5: halfwords and words, descending.

A run records the first 16 wrong bytes of each pass number. In these 1,280
wrong bytes (`python3 prog/analyse.py prog/results/ba*.bin`):

- All are in a word with address bit 2 set, as in sweep.
- The next store goes to the word below, where only address bit 2 differs. Of
  the 1,284 bits lost, that word has a 0 at the same bit for 1,247, and a 1
  for 37. By chance this would be about half.

## Questions

1. Is this a known fault of the GoRV32 1.0 On-Chip RAM?
2. Is there a fix, or a setting that avoids it?
3. Are other devices, such as the GW5A, affected?

## Files

| path | |
|---|---|
| `designs/` | the designs, `build.sh`. In the zip also the bitstreams and the timing and place-and-route reports, in `impl/pnr/` |
| `designs/bareext/ahb_ram.v` | the block RAM on the AHB slave port, one wait state; `tb.v` its testbench |
| `designs/cpuless/` | a test of the block RAM by a state machine, without a CPU, a line on the UART a round; `tb.v`, with an injected fault with `-DFAULT` |
| `ip/` | the three configurations of the GoRV32, `gen.sh` |
| `prog/` | the test programs, `sweep.c` and `btest.c`, `build.sh`, `run.sh`, `run_all.sh`, `show.py`, `analyse.py`; `speed.c`, the cycles of a load and a store on both RAMs. In the zip also the ELFs |
| `prog/results/` | the results of every run |
| `gowin.sh` | where the Gowin EDA is |
| `make_zip.sh` | makes the zip |

## Build from source

The netlists of the GoRV32 are Gowin's IP and are not included. `gen.sh`
generates them from the installed Gowin EDA, as the IP Core Generator does;
for the 32 and 64 KiB configurations the `.ipc` is there too.

```
export GOWIN=/opt/Gowin_V1.9.12.04
sh ip/gen.sh          # the netlists, about 2 minutes
sh designs/build.sh   # the bitstreams, about 1 minute
sh prog/build.sh      # the test programs, with xPack riscv-none-elf-gcc 15.2.0
```

For the 32 KiB configuration, the core generated in the Gowin IDE gives the same
bitstream of `bareext` as the core generated by `gen.sh`; only the creation time
in the file differs.

A changed design has its errors at other addresses, and another number of them.

## Licence

MIT No Attribution (MIT-0).
