# Measuring the menu

How the RAM, the stack, the flash and the times of the menu are measured on a board, so that a measurement can be repeated and compared. The figures themselves: OVERVIEW.md (the current ones), PLAN.md (the log).

## Before and after

- Before and after a change, on the same board, in the same session.
- When the figures before were taken on other code, the code before is built beside the new one (a `git worktree` of its commit) and measured on the same board. Its figures should be those recorded; if not, the method differs, and the difference is found first.
- An experiment is measured on a throwaway branch.

## The stack

- The firmware paints its stack at the start, and after each key prints:
  - `stack used`: the firmware's high-water mark, application and board included;
  - `menu stack`: the menu's part of it, from the stack pointer in `run()` before the menu's first update (`MENU_BASE`; on the Cortex-M boards `msp::read()`, on the ESP32s the address of a local in a function never inlined) down to the deepest painted point. The address of a local in `run()` itself lies inside its frame, not below it: too high a figure.
- `menu: Menu N bytes` at the start: `size_of_val` of the menu, the bus included.
- The display memory: the bitmap, the tile map and the bus's buffers, as the board prints them at the start.
- The feature: `bench` on the STM32G0, the AT32F405, arm_can_tool and the PY32F030; `stack` on the ESP32 and the ESP32-C3 (the ESP32's `bench` puts a whole-screen bitmap on the stack). With `blocking` for the blocking bus, `--no-default-features` for the PY32F030's single DMA buffer (its default `pingpong`, two). On the PY32F030 the feature `view` makes every update slower, by about 4 ms a whole screen at `f239828`: the times without it.
- The tool: `tools/board_bench.py BOARD ELF [demo|arm|KEYFILE] [PORT]`. It flashes, resets, sends the keys one after the "done" of the one before, and prints the most of each line and the key where the menu's stack is deepest. That key can differ from run to run, and so can the most: on the STM32G0 at `fe05110` the same firmware gave a menu's stack of 888 and of 964 bytes over the same keys, the 76 bytes of an interrupt apart (below). The most of several runs is the figure.
- The keys:
  - `demo`: `nnpph1snhv`, a character a key: focus moves, home, a status change, into the settings form, a focus move, home, braille; on the ESP32-C3 also `tt`, the dark theme and back. `v` needs the feature `view`. Before `bcae90a` `nnpph1sshv`: there the second `s` put Language in its edit mode; under `Edit::Select` the same key switches the language.
  - `arm`, arm_can_tool's walk through all its forms but LANGUAGE, which only a change of the language opens: 144 walks, for i and j from 0 to 11, `h`, then `n` i times, `s`, `n` j times, `ss`.
- The Tang Nano 20K: `bench`, loaded and run by `tools/fpga_bench.py m1|rv ELF KEYS` (no flash, no reset: openocd loads the firmware into the soft core); the keys `npsssnsnuud1nnsnsuunnspsnn2snsnsthrnnpptrh`: the demo's walk (`tests/demo.rs`), then the theme, home, refresh, focus moves; before `bcae90a` `npssnssnsn1nsnssnnpsnsnnsnnspsnn2snsnsthrnnpptrh`, the walk of `Edit::UpDown`. On the GoRV32 the room for the stack is what the 32 KiB of fbmem leave (16 KiB before clut-dma `4396851`): the size of the section `.stack` of the ELF (`arm-none-eabi-size -A`); `bench` takes 300 to 400 bytes of the room.
- An interrupt at the menu's deepest point adds its own stack to the figure: on the Cortex-M1 SysTick, every 0.31 s, 40 bytes (32 pushed by the processor, 8 by the handler). A run 40 bytes above the others had one; the figure is the menu's, without it. On the PY32F030 SysTick, every millisecond, 40 bytes; on the STM32G0B1 TIM15, embassy's clock, 76 (32 and 44): in their figures. To see it: the deepest painted words, read by `probe-rs read`; an interrupt left its frame there, with the return value `0xFFFFFFF9` just below it.
- The ESP32-C3's console is its own USB: the tool opens it after the reset, so the start passes unseen; its high-water is kept in the lines after. Its `Menu` line is not seen.
- minimal-ui has no static RAM on a board, but with the feature `clut-dma` its cluts in use, in the section `.clut` (the default theme in RGB444, light and dark: 256 bytes at 2 and 8 bpp, 128 at 4 bpp), placed by the board's linker script (fbmem on both); its only other static is in `sim.rs`, on the PC.

## The flash

From the default build of the board, release.

- Optimized for speed: the same build with the whole firmware at opt-level 3, the tree unchanged: `cargo build --release --config 'profile.release.opt-level=3'`. Every measurement, times and stack too, both ways.

- The crate's code: the text symbols (`nm` types t, T, W) named `minimal_ui::` or `<minimal_ui::`, their sizes summed (`nm -S -C`). The generics compiled into the board count; what the board inlines does not. The crate's named rodata (the corners, the tables) is not counted. The `nm`: `arm-none-eabi-nm` on the Cortex-M boards, `xtensa-esp32-elf-nm` on the ESP32, `llvm-nm` on the ESP32-C3.
- The fonts: the sizes of their symbols.
- The forms and texts, at most: `.rodata` less its named symbols (types r, R), an upper bound: a few of the board's strings are in it. On the ESP32s esp-hal fills it; the demo's forms are counted as on the other boards.
- The whole firmware: on the Cortex-M boards the text of `arm-none-eabi-size`; on the ESP32s the image, `espflash save-image --chip CHIP ELF FILE`, its size.
- arm_can_tool's statistics (docs/arm-can-tool-stats.md): code is `.text` and `.vector_table`; other constants `.rodata` less the fonts.

## The times

- On the Nucleo: `tools/g0_bench.py ELF [KEYS]`, the keys a string (`nnpph1nnh` by default), the ELFs built with `--features bench`, `bench,blocking`, `bench,blocking,nospi` (no SPI: the CPU alone). Each key answers `done N K: US us`.
- On the other boards: the same `done` lines, in the log `tools/board_bench.py` writes beside the ELF.
- On the Tang Nano 20K: `tools/fpga_bench.py m1|rv ELF rrrrrrrnpnpnpnpnpnpnp`, the builds without `bench`, `view` and `image`; the median of the seven `r` and of the seven `n`. The bitstream of clut-dma in the SRAM of the FPGA (`openFPGALoader -b tangnano20k`); software (`--no-default-features`) and clut_dma (the default) on the same bitstream, one after the other; 4 and 8 bpp with the feature `bpp4` or `bpp8`. `tools/fpga_wire.py m1|rv ELF - - KEYS`: the same keys, the image verified after the load. With the feature `clut-dma` a line `requests: R` before each done: the requests to clut_dma of the key.
- What each key measures: a whole screen, the start, `h` and `r`; a focus move, `n` and `p`; the status row, `1`.
- The wire, computed: the bytes of a whole screen's pixels × 8 / the SPI clock (240 × 240 in RGB444 at 32 MHz: 86,400 bytes, 21.6 ms). A whole screen takes at least the wire.
- Several runs, or several keys of a kind, give a range; a range is written as one (9.3–9.8 ms).

## The pixels on the wire

The bytes the panel of the Tang Nano 20K receives, captured, against those the model of the controller receives on the PC: a check of the board at 2, 4 and 8 bpp, in software and by clut_dma.

```
cargo run -p minimal-ui-demo --example wire -- [--4bpp | --8bpp] [--strip 4 | 8 | 16] [--vram N] DIR KEYS
```

- The dump: `DIR/00-start.txt`, then a file a key, each command and its data a line, as clut-dma's `sigrok/decode.sh` prints them. `--vram`: the bytes the About form shows, the board's banner (strips of 8 rows: in software 2,280 at 8 bpp, 1,320 at 4 bpp; with clut_dma two strips, 4,200 and 2,280). Add `--features clut-dma` for the board's default at 2 bpp.
- The board: the firmware loaded, then verified: `load_image ELF; verify_image ELF` in openocd; a byte the DTCM of the Cortex-M1 wrote wrong written again (`mwb`), the image verified, `reset run`.
- A key: clut-dma's `sigrok/capture.sh FILE.sr 100MHz 20000000 CS=f` armed (the DSLogic Plus on SCK, SDA, DC, CS, RES; `sigrok/README.md`), the key sent on the console, then `sigrok/decode.sh FILE.sr`: the same lines as the dump of that key, compared by `cmp` or `diff`.
- The start-up and the clear of the RAM are not in the dump: the first key a whole screen (`h`) aligns the two.
- `tools/fpga_wire.py m1|rv ELF DIR OUT KEYS` does the board's part: the load and the verify, then per key the capture, the decode and the compare with `DIR`, the dump of the same keys; `OUT` the decoded captures. The walk: `h`, then the keys of the stack's walk (The stack), 43 keys.

## clut_dma's RTL

The bytes of clut_dma against those of the software engine, on the PC, by the testbench of clut-dma (`tb/tb_clut_dma.v`, its random memory wait states and SPI stalls) and iverilog (OSS CAD Suite):

```
cargo run -p minimal-ui-demo --features clut-dma --example rtl_requests -- DIR
cd ~/src/clut-dma
iverilog -g2005 -Wall -o DIR/sim rtl/clut_dma.v tb/tb_clut_dma.v
iverilog -g2005 -Wall -P tb_clut_dma.CACHE=0 -o DIR/sim0 rtl/clut_dma.v tb/tb_clut_dma.v
for d in DIR/batch*; do (cd $d && vvp -n ../sim | grep errors && cmp expected.txt out.txt); done
for d in DIR/bpp4/batch* DIR/bpp8/batch*; do (cd $d && vvp -n ../../sim | grep errors && cmp expected.txt out.txt); done
```

- clut-dma: the local tree `~/src/clut-dma`, its `main`, until that is pushed: GitHub's has neither DEPTH nor the 4 and 8 bpp modes, only BPP2 (its testbench then with `-P tb_clut_dma.BPP2=1`).
- Each batch: `0 errors`, and `out.txt` (the bytes of clut_dma) the same as `expected.txt` (the bytes of `expand()`). Also without the cache: the same loops with `sim0`.
- The requests (`examples/rtl_requests.rs`): the demo menu with bitmaps of 2, 30, 1 and 7 tile rows, RGB444 and RGB565, and 35 tile columns, the requests from a high nibble; `DIR/requests.txt` names each.
- At 4 and 8 bpp: `DIR/bpp4/batchNN` and `DIR/bpp8/batchNN`, the requests of `IndexRequest` and the bytes of `expand_index()`, the same keys; 240 wide in strips of 8 (ping-pong) and 16 pixel rows, RGB444 and RGB565, and 280 wide. The format bits of the testbench: NO_MAP (3), the depth in 5:4 (4 bpp `0x20`, 8 bpp `0x30`), as DEPTH, CTRL 7:6; the stride `tile_cols` × BPP bytes.
