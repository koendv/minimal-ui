# Stores corrupt the GoRV32's On-Chip RAM

The material for an issue with Gowin. A store by the GoRV32 to its On-Chip RAM
can change a bit in a word stored a moment before. The same stores to a plain
block RAM on the GoRV32's AHB slave port are correct; the block RAM alone,
without a CPU, is correct.

## The setup

- Board: Sipeed Tang Nano 20K, GW2AR-LV18QN88C8/I7.
- Gowin EDA 1.9.12.04, Linux; the IP Gowin_GoRV32 1.0 (`IDE/ipcore/GowinGoRV32`).
- The GoRV32 at 24 MHz (hclk, from the rPLL on the 27 MHz crystal); timing met
  in every design.
- openocd 0.12.0 (xPack), a CMSIS-DAP probe on the soft core's JTAG pins
  (TCK 73, TMS 74, TDI 75, TDO 76); the RISC-V debug module of the IP.
- misa 0x40001104: RV32IMC.

## The test: btest

`prog/btest.c`, run by the core from On-Chip RAM, over a region of 32 KiB
(`btest`) or 16 KiB (`btest16`, `btestx`). Six seeds, each seven passes:

| pass | |
|---|---|
| 0, 1 | byte stores, ascending, then descending |
| 2, 3 | halfword stores, ascending, then descending |
| 4, 5 | word stores, ascending, then descending |
| 6 | read a byte, change one nibble, store it |

The values come from a hash of the address and the seed. Each store is read
back at once, and the whole region again after the pass. The first 96 wrong
bytes are recorded: pass, address, value read, value wanted.

## The results

Each run is the six seeds; "wrong bytes" counts the reads that were wrong.

| design | IP configuration | region tested | wrong bytes a run |
|---|---|---|---|
| clut-dma's RISC-V build | 64 KiB, all ports | upper 32 KiB | 2,513 to 2,665 |
| | | lower 32 KiB | 3,784 |
| `bare64` | 64 KiB, AHB master and slave, APB slave, all tied off | each 32 KiB half | 2,484 to 3,386 |
| `bare32` | 32 KiB, the same ports | each 16 KiB half | 1,147 to 1,474 |
| `baremin` | 32 KiB, UART1 only, no other port | each 16 KiB half | 892 to 1,224 |
| `bareext` | 32 KiB, all ports; 16 KiB block RAM on the AHB slave port | the block RAM, 0xE8000000 | 0, two runs |
| | | On-Chip RAM, 0x40004000, the same program | 952 |
| `cpuless` | no CPU: the same passes by a state machine, 16 KiB block RAM, 32 bits with byte enables | all | 0 in 409 rounds |

What the wrong bytes look like:

- The read right after the store is always correct; the wrong value shows
  only after later stores.
- Only the descending passes (1, 3, 5) produce them; a store disturbs the word
  stored just before, at the address above.
- After descending byte stores: byte 3 of a word, one bit lost. After
  descending halfword stores: bytes 2 and 3. After descending word stores:
  mostly byte 0 of the word above.
- The addresses differ between bitstreams, and between runs on one bitstream.

The Cortex-M1 (Gowin_EMPU_M1, same board, same software) shows a related fault
in its DTCM: a write changes a bit of the word next to it, found as one wrong
byte after a firmware load by openocd.

## Speed: the On-Chip RAM and the block RAM on the AHB slave port

`prog/speed.c`, cycles a loop iteration (one load or store, three loop
instructions), at 24 MHz:

| | AHB slave block RAM (one wait state) | On-Chip RAM |
|---|---|---|
| word store | 4.0 | 5.0 |
| byte store | 3.0 | 4.0 |
| word load | 7.0 | 6.0 |
| byte load | 10.0 | 9.0 |

## The files

| path | |
|---|---|
| `ip/gorv32_64k/`, `ip/gorv32_32k/` | the IP's `.ipc`: 64 and 32 KiB, AHB master, AHB slave, APB slave, UART1, user interrupts; the netlist `gowin_gorv32.v` generated from it, not in git |
| `ip/gorv32_min/` | the minimal IP: `gorv32_config.vh` (`ONCHIP_RAM_SIZE 13`, `UART1_SUPPORT`), the GowinSynthesis project of the IP's own sources; its netlist generated, not in git |
| `designs/bare64`, `bare32`, `baremin` | the IP alone: clocks, reset, JTAG, UART; every port tied off |
| `designs/bareext` | `bare32` with `ahb_ram.v` on the AHB slave port: 16 KiB, every access one wait state, no write buffer; `tb.v` its testbench (iverilog) |
| `designs/cpuless` | the block RAM test without a CPU: `top.v`, the passes of btest as a state machine, a line on the UART (115200) a round; `tb.v`, with a fault model (`-DFAULT`) |
| `prog/` | `btest.c` (32 KiB), `btest16.c` (16 KiB), `btestx.c` (16 KiB, with the cycles), `speed.c`; `start.S`, `link.ld`; `host.c`, btest on the PC; `build.sh`, `run.sh`, `show.py` |
| `prog/results/` | the result dumps: `bare-*` (bare64), `b32-*` (bare32), `bm-*` (baremin), `res-*` (clut-dma's build), `x-*` (bareext) |

## To reproduce

The netlists of the IP are generated (below), the rest is here:

```
cd designs/bareext
G=/opt/Gowin_V1.9.12.04
env LD_LIBRARY_PATH=$G/IDE/lib $G/IDE/bin/gw_sh build.tcl
openFPGALoader -b tangnano20k impl/pnr/bareext_rv.fs
cd ../../prog; sh build.sh
sh run.sh btestx-ext.elf 0x40000000 0x40003000 90 results/ext.bin
sh run.sh btestx-onchip.elf 0x40000000 0x40003000 90 results/onchip.bin
```

On Ubuntu `gw_sh` may need `LD_PRELOAD=/usr/lib/x86_64-linux-gnu/libfreetype.so.6`.
`run.sh` takes openocd's configuration from clut-dma
(`fpga/tang_nano_20k_riscv/rv.cfg`), or from `RV_CFG`.
First the netlists: for `ip/gorv32_64k` and `ip/gorv32_32k`, in the IP
Core Generator of the Gowin IDE, load the `.ipc` and generate
`gowin_gorv32.v` in its directory; for `ip/gorv32_min`, there,
`GowinSynthesis -prj gowin_gorv32.prj`, then rename `gowin_gorv32.vg` to
`gowin_gorv32.v`.
