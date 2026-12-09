# minimal-ui: plan

The order of work, in phases. INTENT.md says what the crate is for, DESIGN.md how it is made.
Each phase ends with its check passing and a commit; the next phase starts after a look by the author.

## Rules

- Nothing outside this repository changes: clut-dma, mui_2bpp and the demo are read only, the reference.
- Hardware details (pins, wiring, clocks) are agreed before they are used, not invented.
- Numbers in the documents are measured; an estimate says that it is one.

## Phase 0: the workspace

- A cargo workspace: the crate `minimal-ui` (`no_std`), the font tool (host), the examples per board, the tests (host).
- Licence files: MIT-0 for the crate (MIT until 2026-11-20); the notices of what it ships (DESIGN.md, Licences shipped).
- Check: `cargo build` and `cargo test` on the PC, empty.

## Phase 1: the format and the fonts, on the PC

- The clut-dma memory design: the 2 bpp bitmap, the tile map, the clut; the colour expansion to RGB444, 3 bytes per 2 pixels.
- The two themes, Material light and Material dark: the colours of the demo (`clut-dma/esp32/main/colors.c`), constants in flash.
- The roles, the zones and the rounded corners of mui_2bpp; the blends at build time, by `build.rs`. The corners as a constant of four glyphs, the levels of mui_2bpp's `u8g2_DrawDisc()` for radius 7, recomputed by a unit test.
- The font tool, a port of `fontconv.py`, and the slimming; the build step reading the forms file and the list of run-time characters.
  `fontconv.py` renders with FreeType (through Pillow), hinted and anti-aliased; the tool, on the PC, uses FreeType too (`freetype-rs`), so the bytes can be the same. No C in the crate; the tool is not the crate.
- Drawing a glyph, 2 bpp, anti-aliased.
- Check: the cluts of both themes are the same bytes as mui_2bpp's (`u8g2_SetRoleColor()`, `tools/clutline.py`); the font tool writes the same bytes as `fontconv.py` for the same font and characters (FreeType 2.13.2 in Pillow and on the system); a text drawn on the PC is the same pixels as mui_2bpp draws it.
  If the font bytes differ for reasons outside the port, drawing is checked first against the generated font of mui_2bpp (`font_noto_sc_24.c`).

## Phase 2: forms and fields, on the PC

- Forms as typed constants, `const fn check`, the kinds of field, width, the edit mode, the buttons (go to, back, exit), the trait of the state.
- `update(event, &mut state)`: the focus, partial updates by tile rows, refresh, home, back one level, the theme.
- The scroll group, with its mark for more rows above or below.
- The status row, as a role: icons from the state; the event status.
- A display on the PC that records the frames as PNM, through the same expansion as the board.
- The preview (`cargo run -p preview -- FORMS KEYS`): frames as PNM and as braille; the braille printer is made here and used again by remote support in phase 5.
- The checks at compile time with a fixed message per rule.
- Check: each rule of `check()` broken once on purpose, and its message read.
- Check: the demo menu and the forms of `mui_test`, translated, with the key sequences of `make demo` and `mui_test`: the same frames as mui_2bpp.
  The references drawn by mui_2bpp with the fonts of fonttool, as in phase 1: the controls and icons from the variable font of Material Symbols differ in a few pixels from mui_2bpp's own.
  The edit mode is one setting per application, but `mui_test` mixes the modes (13 fields `mse`, 14 `mud`): two builds, one per mode, each compared on its own fields. The screens with a scroll group: reference frames made here, approved once by eye.

Done (2026-11-19): the demo (39 frames, buffers of 1, 2 and all tile rows) and mui_test forms 10, 11, 12, 17 (both edit modes) the same frames as mui_2bpp; the other mui_test forms their own reference, approved by eye (tests/ref/data/own.txt); check() with a message per rule; the printer and the preview (`cargo run --example preview -- KEYS`, `minimal_ui_sim::preview`); the build step per user interface. Pulled forward from phase 3: the ST7789 driver, and its model on the PC (minimal-ui-sim).

## Phase 3: the ESP32

- The ST7789 driver, concrete, on the blocking `SpiDevice` and a DC pin.
- An example for the ESP32 board of the clut-dma demo, with `esp-hal`, the same pins as the demo; Xtensa toolchain (`. ~/export-esp.sh`).
- The SPI stream on the console, as the demo, for `stream.py` and `fpga/tb/st7789.py` of clut-dma.
- Check: the frames of the board, from the SPI stream, the same as the PC frames of phase 2; one look at the panel.
- Measured: the time of a whole screen and of a focus change, the RAM.

Done (2026-11-19): boards/esp32, the demo menu on an ESP32-WROVER-B (revision 1.0; esp-hal's minimum chip revision lowered from 3.0); tools/board_check.py: 39 frames from the SPI stream of the board, the screens and tile rows the same as the reference.
Measured at 160 MHz, SPI 40 MHz, blocking, no DMA (`boards/esp32`, features rows2, full, nospi):

| bitmap | RAM (bitmap + map + transmit) | whole screen | focus change (8 tile rows) | a field (4) | status row (2) |
|---|---|---|---|---|---|
| one tile row | 1,290 bytes | 49–61 ms | 14 ms | 7–9 ms | 4 ms |
| two tile rows | 1,770 bytes | 48 ms | 13 ms | 7 ms | 4 ms |
| whole screen | 15,210 bytes | 44 ms | 12 ms | 7 ms | 4 ms |
| one tile row, no SPI | | 27 ms | 7.5 ms | | |
| whole screen, no SPI | | 19 ms | 5.7 ms | | |

The SPI alone would be 17.3 ms for a whole screen. With a blocking SPI the CPU (drawing and the colour expansion, 19–27 ms) and the SPI (about 25 ms with the driver) add up: here the CPU is not small beside the SPI.

The bus with DMA, two buffers in ping-pong (2026-11-19, `boards/esp32/src/dma_bus.rs`): the colours of the next pixel rows computed while the SPI sends the rows before; the board check passes. Measured, a whole screen and a focus change:

| bitmap | pixel rows a transfer | RAM | whole screen | focus change | a field | status row |
|---|---|---|---|---|---|---|
| one tile row | blocking SpiBus | 1,290 bytes | 49–61 ms | 14 ms | 7–9 ms | 4 ms |
| one tile row | 1 | 1,650 bytes | 37 ms | 10.6 ms | 5.9 ms | 3.0 ms |
| one tile row | 2 | 2,370 bytes | 36 ms | 10.2 ms | 5.8 ms | 3.0 ms |
| one tile row | 4 | 3,810 bytes | 35 ms | 10.2 ms | 5.9 ms | 3.1 ms |
| one tile row | 8 | 6,690 bytes | 40 ms | 11.3 ms | 6.3 ms | 3.5 ms |
| whole screen | blocking SpiBus | 15,210 bytes | 44 ms | 12 ms | 7 ms | 4 ms |
| whole screen | 1 | 15,570 bytes | 24 ms | 7.2 ms | 4.5 ms | 2.5 ms |
| whole screen | 2 | 16,290 bytes | 23 ms | 6.9 ms | 4.3 ms | 2.5 ms |
| whole screen | 4 | 17,730 bytes | 22 ms | 6.9 ms | 4.4 ms | 2.6 ms |
| whole screen | 8 | 20,610 bytes | 22 ms | 7.1 ms | 4.6 ms | 2.8 ms |

With the whole screen as bitmap, a whole screen comes near the SPI (17.3 ms) and the drawing (2.8 ms). With one tile row each pass draws the whole form first, and that is not hidden. Two pixel rows a transfer: the default.

The expansion by the table of a palette (2026-11-19): the 24 bytes to the ST7789 for the 16 pairs of codes of a palette (4 + 16 + 4: byte 0 by the first pixel, byte 1 by both, byte 2 by the second), computed when the palette of a tile changes, a few times a row. The colours of a whole screen on the ESP32, opt-level 3, the inputs hidden from the compiler: 9.0 ms; a table of all palettes in flash 13.3 ms. (A first bench showed 5.0 and 5.2 ms: there the compiler knew the clut as a constant.) The crate is built at opt-level 3 (`boards/esp32`, profile override; at opt-level s the expansion was 16.4 ms). Whole updates after the change:

| bitmap | bus | whole screen | focus change | a field | status row |
|---|---|---|---|---|---|
| one tile row | blocking SpiBus | 48.6 ms | 13.3 ms | 7.4 ms | 3.6 ms |
| whole screen | blocking SpiBus | 36.7 ms | 10.3 ms | 5.9 ms | 3.0 ms |
| one tile row | DMA, 2 rows a transfer | 33.5 ms | 9.6 ms | 5.5 ms | 2.8 ms |
| whole screen | DMA, 2 rows a transfer | 21.6 ms | 6.5 ms | 4.1 ms | 2.3 ms |

## Phase 4: the column window

- The proposal of DESIGN.md: per update a rectangle of tile rows × tile columns, the bounding box of what changed; CASET beside RASET.
- Check: the frames unchanged; the bytes sent per update measured against whole rows.
- If the rectangle turns out too complex: back to whole rows, and the proposal goes.

Done (2026-11-19): the column window, read from the tile map (DESIGN.md). All frames the same; the partial updates of the demo 311,808 bytes instead of 472,320 (66%), the keys of the demo all together 88%. On the board (DMA, one tile row): a narrow field (an option, the bar, a checkbox) 3.4–4.9 ms instead of about 5.5 ms; a focus change between full-width lines unchanged, 8–9 ms; there the drawing of the passes is the time.

## Phase 5: remote support

- `console(line, &mut state, &mut impl Write)`: events, prefix matched, several on one line; `screen` as braille (the printer of phase 2) and as PNM.
- Check: the PNM printed by the board is the same as the PC frame; braille looked at once.

Done (2026-11-19): `Menu::console()`, the words `mui next prev select up down home view image`, every word its own first letter; the board reads console lines; tools/board_check.py sends the demo keys as lines: 39 frames the same as the reference, and the PNM of `mui image` the same as the last frame (44 s at 115200 baud).

## Phase 6: the STM32G0

- An example for the Nucleo-G0B1RE: stable Rust (`thumbv6m-none-eabi`), a buffer of one tile row; the HAL and the pins agreed at the start of the phase.
- The Embassy examples: on the ESP32 the UI on the second core; on the STM32G0 the UI at low priority.
- Check: the frames the same as the PC frames.
- The G0B1RE has 144 KiB of RAM, more than the 8–64 KiB of INTENT.md; what counts is the RAM the crate uses, with one tile row.
- Measured, once: the flash of the crate (code, fonts, forms) against the 20–30 KiB of INTENT.md; the RAM; the time of a whole screen.
- The column window: measured with and without it on the STM32G0 (a slower SPI); kept if it saves noticeably there, else dropped (decided 2026-11-19: on the ESP32 it saves about 1 ms on narrow fields, below what is felt).
  Done (2026-11-19): dropped. On the G0 the 21 demo keys it changes: DMA 13.2 ms against 15.3 ms whole tile rows, blocking 17.0 against 22.7 ms; with DMA the time is the drawing.
- The Nucleo-G0B1RE: done (2026-11-19), boards/stm32g0, embassy-stm32, SPI1 32 MHz, the DMA bus in ping-pong (DMA1 channel 1, polled); flash prefetch on (off after reset, a quarter of the computation). Board check: 39 frames and `mui image` the same.
- The Embassy examples: done (2026-11-19), `src/bin/embassy.rs` on both boards; the crate unchanged. The G0: the ui and console tasks in the thread-mode executor, a 1 ms ticker in an interrupt executor (CEC, priority 1): at most 13 µs late, against 72 ms in thread mode beside the UI (feature ticker-low). The ESP32 (esp-rtos 0.4): the ui task on core 1, the ticker and the console on core 0: at most 0.36 ms late, against 233 ms on one core (feature same-core; the panel's init delays included). The board check on both: 39 frames and `mui image` the same.

## Phase 7: the documents

- README for the user of the crate: the aim, a form, the state, the loop, the numbers measured in phases 3 and 6.
- The examples as the documentation of the boards: a form set per board that builds as it is.
- `AGENTS.md`, the guide for an agent; and a skill for an agent (`SKILL.md`): how to write a user interface with minimal-ui, step by step: the state and its ids, the forms, check(), the preview, the build step.
- Check: an agent, with `AGENTS.md` and the preview only, without this repository's history, makes a small menu that builds and looks as asked.
- INTENT.md and DESIGN.md brought up to date with what was built.

Done (2026-11-19):
- The preview is the console on the PC: the same words as the board (`n p s u d h v i`).
- `template/`, `SKILL.md`, `AGENTS.md`, `README.md`; INTENT.md and DESIGN.md up to date.
- The boards take their fonts from the build step, byte-identical to the test fonts.
- The fresh-agent check: an agent with SKILL.md, AGENTS.md and the template alone made a coffee-grinder menu (a bar with its number, an exit, a checkbox, a choice screen, a battery icon) that built and looked as asked. From its frictions: SKILL.md fixed, and check() gained the right and left edge (a bar's number ran off the screen unseen).
- Not rerun: the board check after the build-step change (both boards off USB); the fonts are the same bytes.

## After the plan: the AT32F405 board (2026-11-19)

The at32f405-app debugger board (AT32F405RCT7, ST7789V 240 × 280 with a CST816T touch controller, the panel P169H002-CTP), at the author's request: `boards/at32f405`.

- No HAL: clocks, GPIO, SPI3, TMR1, TMR2, USART1, I2C1 and EXINT by their registers (at32f4xx-pac 0.4). Flashed with probe-rs (CMSIS-DAP) or Black Magic Debug; the board's UF2 bootloader is overwritten (a backup was taken).
- What it took, measured against the board's own firmware (its registers read over SWD, `at32f405-app-registers.txt`): CS high for about a microsecond between transfers (held low, or pulsed for 10 ns, the panel stays dark; found last, after the clock, the store width, the read-back, bit-banging and a copy of all GPIO registers ruled out the rest); each byte a byte store read back once received; LVGL's start-up and panel settings; TOUCH_RST high; SPI3 at 27 MHz. An early clock setup with two wrong codes (PLL / 2, LDO too low) ran the core at 432 MHz; recovered by BOOT0.
- The whole panel as the screen, the demo's forms as they are; the panel memory cleared before display on. Console on USART1; TMR2 as the clock (a probe stops the cycle counter when it detaches).
- Touch, first: the CST816T in fast mode (clicks and swipes, reported at once), its interrupt latched by EXINT13. Swipes: up/down next/prev, left/right up/down. A click is `Event::Tap` (crate, DESIGN.md Touch): the nearest field; buttons act at once, a value field is selected first and then stepped by screen half. Rows of 32 px are 3.7 mm: too small for a finger to aim at.
- The DMA bus (2026-11-20): DMA1 channel 6, DMAMUX request 0x0F, two buffers of two pixel rows in ping-pong, as the board's firmware sets its DMA up. Whole screen 32.9 ms, focus 7.8 ms (blocking 61.5, 14.4); the wire alone takes 29.9 ms for a whole screen at 27 MHz. Display memory 2,445 bytes. The panel checked by eye. Then one pixel row per buffer: 33.5 ms, 8.1 ms, 720 bytes less (display memory 1,725 bytes); kept. A test at 54 MHz (SPI3 / 2) showed it works: whole screen 20.3 ms, focus 5.0 ms, the panel clean; switched back to 27 MHz, ample safety margin (the ST7789V datasheet gives a 66 ns write cycle, the ST7789V3 16 ns; which controller the panel has is not known).
- Touch, then (2026-11-20): relative navigation, nothing aimed at, after the author's touch_nav (~/src/touch_nav). Two crates in the workspace, minimal-ui depending on neither:
  - `touch-nav`: a port of touch_nav.c with its 26 trace tests; `Config` with the panel's ideal size and margins (240 x 280, 14 and 6, measured twice on the panel: x reached 6..16 and 228..233, y 1..6 and 272..278). Changes: the long press gives nothing; Back is a swipe from the right band (x >= 212) at least 96 px to the left (a natural swipe lifts a third of the way from the left edge: measured x 65..104; a left-edge band worked only for slow swipes). A position mode besides auto-repeat: a step per notch crossed (vertically every 32 px, a menu row; horizontally 24, 16, 16, 12 px), hysteresis 4 px, nothing by time; kept incrementally, as a summed table became a multiply in the M0+ object. Integer only: no multiply or divide, 1,532 bytes of code.
  - The back swipe moved to the left edge (2026-11-21), as Apple Watch and Wear OS go back: from the left band (x < 28), at least 96 px to the right. The tests replay the measured right-edge swipes mirrored, and one swipe measured from the left edge; the travel not yet measured in this direction.
  - `cst816t`: the CST816S/T/D in coordinate mode on embedded-hal 1.0, a port of cst816.c with its simulated-chip tests. Measured on the board first: status codes as `XH >> 6`, finger count 0 at the lift, INT on every 30 ms report, a 16.8 s hold without a chip reset.
  - The crate: `Event::Back` (as a Back button), `Event::Step { up, size }` (the focused value by size, held at its ends, never wrapping: a two-entry choice stays at its second entry), `Event::Move { down, n }` (the focus by n fields, held at the first and last; Next and Prev, for keys, keep their wrap).
  - The board: TOUCH_INT latched by EXINT13, the chip read on each pulse (its 30 ms rhythm) or every 60 ms while touched; no I2C while idle. Tap: Select (the focused field); drag up/down: Move; left/right: Step; the back swipe: Back.
  - Tuning on the board, with the author: touch_nav.c's defaults were too sensitive (runs of 10 to 22 repeats; dead zone 25 px, first repeat 600 ms, bands 32 px were better); then without acceleration (a fixed repeat, steps of 1: short forms, small ranges); then the position mode, kept: "good".
- Done: the board check on this board, checked by the author (2026-11-23).

## After the plan: the PY32F030 board (2026-11-20)

The author's own board: a PY32F030F28P6TU (Cortex-M0+, 48 MHz, 64 KiB flash, 8 KiB RAM, TSSOP-20) with the same P169H002-CTP panel. First a paper check (py32f0xx-hal for SPI, DMA and I2C), and the pin map from the schematic against the datasheet.

- py32f0xx-hal 0.6.1 (`py32f030xx8`): clocks (HSI 24 MHz, PLL 48 MHz), GPIO, SPI1, TIM3; the DMA bus and the panel commands by registers, as on the AT32F405.
- SPI1 at 24 MHz (/2): SCK PA5 (through 33 ohm), MOSI PA7, CS PA4, DC PA3, RST PA12. Backlight PA2, TIM3 CH1 PWM 50%, 20 kHz. The panel started as on the AT32F405.
- The console by RTT over SWD (rtt-target, openocd's RTT server: `tools/py32f030-rtt.cfg`, TCP port 9090); the board's USART1 did not reach the probe.
- Touch: the schematic puts I2C on PA0/PA1, which have no I2C function: I2C by GPIO (`src/i2c.rs`, embedded-hal 1.0, about 100 kHz) for the `cst816t` crate. The touch INT reached no MCU pin: a wire to PB6. No reset line: the chip is set up on the first touch if asleep at start. touch-nav in position mode, the AT32F405's `NAV`: "works, smooth".
- A dark panel at first, with the backlight on: SPI1 at 24 and 6 MHz, bit-banged, CS held low, two panels, the pins tested for shorts by the probe. An intermittent contact at the FPC; it came back by itself. Test features kept: `bitbang`, `cs-low`, `toggle`.
- The demo's about form wrote mui_2bpp's 14.6 KB on every board: now each board's own display memory (`vram`, by `size_of_val`), 14.6 KB on the PC only.
- RTT (2026-11-20): output that blocks when the 1 KiB buffer is full stops the board without a host; output that drops loses most of a long `mui v` at openocd's 100 ms poll; a 1 ms poll locked the board up within seconds (a HardFault, the stack pointer corrupt). Conclusion: use RTT sparingly; rewire and rewrite for a serial console and the hardware I2C.
- For a next revision of the board: a serial console that reaches the probe; I2C on PF0/PF1 (AF12), INT to a free pin (PB6 as wired, or PA6), a larger R9 (100 ohm draws some 25 mA from PA2), the backlight current (5.1 ohm: about 60 mA, the panel's maximum).
- The next revision, decided with the author (2026-11-22; datasheets: PY32F030 Rev1.3, `~/src/doc/PY32F030.pdf`; Q1 JSCJ SS8050, LCSC C2150, rank H, hFE 200-350 at 100 mA):
  - The console on USART1, TX PB6, RX PB7 (AF0 both), to the probe's serial port; RTT dropped (its 1.1 KiB of buffers, openocd, and the care its polling needs in measurements).
  - The touch INT on PB5 (pin 12), off PB6: on the side of the touch I2C (PF0/PF1), away from the SPI's SCK PA5 and MOSI PA7, which flank PA6, the other free pin. The firmware polls INT: one pin to change.
  - R9 (PA2 to Q1's base) 1 kOhm instead of 100 Ohm: the base 2.5 mA, a forced gain of about 24 at the backlight's 60 mA, far inside the H rank's 200; PA2 well inside its 8 mA (VOH specified) and 20 mA (absolute maximum, any pin sourcing), which 100 Ohm, about 26 mA, exceeds. Accepted range about 270 Ohm (8 mA from PA2) to 2.7 kOhm (a forced gain a third of the minimum hFE); above 2.2 kOhm the saturation margin thins and, with only about 0.3 V across the 5.1 Ohm, Q1's saturation voltage would dim the backlight. The 10 kOhm pull-down (Q1 off while PA2 floats at reset) takes some 75 uA, nothing.
  - I2C on PF0/PF1 and the backlight current as above, not yet decided.
- Done: the board check on this board, checked by the author (2026-11-23).
- Open: solder the touch INT wire to PB5; then `TOUCH_INT = true` in `boards/py32f030/src/main.rs`.

## After the plan: the tile map of the bitmap's tile rows (2026-11-22)

The tile map was the whole screen (525 bytes on 240 × 280), whatever the bitmap; with one tile row it was larger than the bitmap (480). It was set again at every update and read only in the tile rows of the pass. Now it holds the tile rows of the bitmap: `map_len(width, rows)`, as `buffer_len()`.

- `reset_map()` per pass, the tile rows of the pass; `mark_tiles()` and `mark_bar()` write only there (`Canvas::map_tile()`), the corners of a bar still from the whole bar; `expand_row()` and the printers index the map from the bitmap's first tile row.
- `Menu::new()` stops on a map of other tile rows than the bitmap's, and on a bitmap that is not one to all whole tile rows.
- Tests: all frames the same; the demo also with a bitmap of 7 tile rows; `tests/reference.rs` compares the tile map of each pass of 1, 2 and 7 tile rows with the rows of the full map; three tests of the sizes.
- The tile map 15 bytes for one tile row instead of 525 (240 × 280) or 450 (240 × 240).
- Measured on the STM32G0 (Nucleo-G0B1RE, SPI 32 MHz, one tile row, feature bench; the code before and after on the same board, the same day):

  | | before | after |
  |---|---|---|
  | display memory, DMA | 2,370 bytes | 1,935 bytes |
  | stack high-water, DMA | 4,284 bytes | 3,868 bytes |
  | whole screen, DMA | 52.7 ms | 49.2 ms |
  | focus move, DMA | 16.8–17.2 ms | 13.9–14.2 ms |
  | status row, DMA | 6.6 ms | 3.7 ms |
  | display memory, blocking | 1,290 bytes | 855 bytes |
  | stack high-water, blocking | 3,060 bytes | 2,644 bytes |
  | whole screen, blocking | 90.4 ms | 86.8 ms |
  | focus move, blocking | 26.7–27.1 ms | 23.7–24.1 ms |
  | status row, blocking | 8.9 ms | 6.0 ms |

  The time saved, about 3 ms an update, is the tile map of the whole screen reset once per update and the roles of all fields written in every pass; it counts most for the short updates (the status row: 3 passes, the whole map reset). The SPI alone unchanged (21.7 ms DMA, 40.7 ms blocking). Board check (feature stream): 39 frames the same as the reference, and `mui image` the same as the last frame.
- Measured on the PC (release, the demo, one tile row, a bus that sends nothing, so drawing and colours only; noisy, two runs of three, alternating): a whole screen 128–156 µs before, 124–146 µs after; a focus move 39–53 µs before, 36–40 µs after. The roles of the 30 tile rows are no longer written in each of the 30 passes.
- Flash, release: +48 bytes (STM32G0) to +268 bytes (arm-can-tool), mostly the messages of the size checks.
- OVERVIEW.md and DESIGN.md: the STM32G0's numbers after the change.
- The ESP32 (ESP32-WROVER-B, 160 MHz, SPI 40 MHz; the code before and after on the same board, the same day): board check, 39 frames the same as the reference, and `mui image`. The times, in ms:

  | | before | after |
  |---|---|---|
  | whole screen, one tile row, DMA | 25.7 | 28.6 |
  | focus move, one tile row, DMA | 7.5–7.8 | 8.1–8.4 |
  | status row, one tile row, DMA | 2.3 | 2.2 |
  | whole screen, one tile row, blocking | 40.3 | 44.4 |
  | focus move, one tile row, blocking | 11.3–11.6 | 12.2–12.5 |
  | whole screen, full bitmap, DMA | 20.9 | 20.8 |
  | focus move, full bitmap, DMA | 6.4–6.8 | 6.2–6.5 |

  Slower with one tile row, against the STM32G0 and the PC. The cause is not established on the ESP32: the code runs from flash through the ESP32's cache, and where it lands moves the times by as much. The same code before the change, built with the feature bench (a benchmark run once at the start, then not again), takes 29.8 ms for a whole screen instead of 25.7, and 8.6 ms for a focus move instead of 7.5; after the change, with bench, 31.2 and 8.7. The colours alone (bench) 9.0 ms before and after. With 30 passes a screen, the drawing code runs 30 times, and a cache miss in it counts 30 times; with the full bitmap, one pass, the two are the same. The change itself (fewer writes to the tile map) is measured on the STM32G0, which runs from internal flash without a cache. To measure such a change on the ESP32: the drawing code in IRAM, or several builds of each.
  The ESP32's numbers in OVERVIEW.md (33.5 and 21.6 ms) are older than both: from phase 3, before the later changes to the menu.
- Done: the AT32F405 and PY32F030 measured after the change, in "the boards measured again" below. Before that: not yet measured after the change (by the sizes, an estimate: display memory 1,725 to 1,215 bytes on the AT32F405 and PY32F030); their numbers in OVERVIEW.md are from before.

## After the plan: the crate as published (2026-11-22)

minimal-ui is to be publishable on crates.io, with minimal-ui-fonts, which every user interface needs for its build step. The crate's directory is now its published sources: `src/` and `build.rs`. The demos, the tests against the references and the preview moved to `minimal-ui-demo/` (not published): `demo/`, `tests/`, `examples/`, the test fonts in `tests/fonts/`. Before, the package shipped the tests, which read `../tests/ref/data` outside the crate and lost the feature `sim` with the self dev-dependency, and the test fonts, about 250 KiB. The boards and the GIF tool include the forms from `minimal-ui-demo/demo/`. The commands at the root unchanged (`cargo test --workspace`, `cargo run --example preview`, `cargo test --test own`). All tests the same; the boards and the GIF tool build.

Open, the author's: the licence field of minimal-ui (`MIT-0 AND MIT`; `src/fonts/controls_28.rs` is from Material Symbols, Apache 2.0) and the licence files in the packages (none now); the README of each crate on crates.io; versions; `repository` and `documentation`; `publish = false` on each crate until the author's word.

## After the plan: the screen as constants, measured (2026-11-22)

Would the compiler, knowing the screen and the bitmap's height as constants, make the menu faster? Measured on the STM32G0 (Nucleo-G0B1RE, one tile row; the board at opt-level s, the crate at 3; flash release):

| | flash | whole screen, DMA | focus, DMA | status row, DMA | whole screen, blocking |
|---|---|---|---|---|---|
| the code before | 47,804 | 49.2 ms | 13.9–14.2 ms | 3.66 ms | 86.8 ms |
| constants typed into the crate (throwaway) | 47,204 | 48.0 ms | 13.5–13.9 ms | 3.57 ms | 85.4 ms |
| constants and fixed-size arrays typed into the crate (throwaway) | 47,624 | 42.5 ms | 12.0–12.3 ms | 3.20 ms | 78.1 ms |
| generics: a `Layout` trait, `Memory<N, M>` (throwaway, first stage) | 45,636 | 72.3 ms | 19.9–20.3 ms | 5.17 ms | 110.7 ms |
| the same, the whole firmware at opt-level 3 | 59,228 | 41.6 ms | 11.7–12.0 ms | 3.13 ms | |
| the code before, the whole firmware at opt-level 3 | 59,824 | 48.0 ms | 13.5–13.8 ms | 3.56 ms | |
| kept: expand_row takes its lengths once | 47,768 | 46.1 ms | 13.0–13.4 ms | 3.45 ms | 84.3 ms |

- Most of the gain of constants is in the bounds checks the compiler can then drop: half in the colour expansion (one pixel row at a time), half in the drawing.
- Generics do not give it on stable Rust: generic code is compiled in the crate that uses it, the board, at the board's opt-level s (flash: the PY32F030 has 64 KiB); `#[inline(always)]` does not help; `#[optimize(speed)]` is nightly only; with fat LTO, opt-level 3 for the board crate is opt-level 3 for all, 11 KiB more flash.
- Constants inside the crate (the throwaway) keep the menu compiled at the crate's opt-level 3: build-time constants (`env!`, as esp-hal's `ESP_HAL_CONFIG_*`) would give that, expected about 42.5 ms; not done: the tests with several screens would need a build each.
- Kept: `expand_row()` takes the lengths of its slices once, before its loop: no API change, 6% by DMA, 3% blocking (the SPI's share larger). All frames the same.
- Tried and dropped: the same in `Canvas::draw_glyph()` (the columns clipped once a glyph, a row of the bitmap once a glyph row): the check of the glyph data stays, and the bitmap's needs an explicit compare; 45.6 instead of 46.1 ms a whole screen by DMA (1%), 72 bytes more flash and stack: not worth the less plain loop.
- The experiments were on throwaway branches, deleted after (2026-11-22); their results are the table above.

## After the plan: a pass draws only its own items (2026-11-22)

Each pass drew every item of the form and clipped it to the pass: with a bitmap of one tile row, every glyph of every label looked up and decoded in all 30 or 35 passes of a screen. Now an item is drawn only in the passes its tile rows meet (DESIGN.md, An item draws only in its tile rows): `Ui::line_tile_rows` (4) the height of a line; check() stops the build on an item whose bar takes more tile rows; `const DRAW_ALL` in menu.rs to compare. The same firmware, `DRAW_ALL` true and false, one tile row:

| board | whole screen, DMA | focus, DMA | status row, DMA | whole screen, blocking | focus, blocking |
|---|---|---|---|---|---|
| STM32G0B1 | 46.2 → 35.0 ms (−24%) | 13.0–13.4 → 10.1–10.6 ms | 3.46 → 2.59 ms | 84.3 → 71.5 ms | 23.1–23.4 → 20.0–20.5 ms |
| PY32F030 (2 DMA buffers) | 110.4 → 82.0 ms (−26%) | 27.0–27.8 → 21.4–22.5 ms | 6.97 → 5.34 ms | 167.8 → 139.2 ms | 40.1–40.8 → 34.5–35.5 ms |
| ESP32 | 27.7 → 23.5 ms (−15%) | 7.8–8.1 → 6.3–6.7 ms | 2.16 → 1.81 ms | 41.5 → 34.7 ms | 11.4–11.8 → 9.7–10.1 ms |
| ESP32, full bitmap | 20.8 → 20.9 ms (one pass: nothing to skip) | | | | |
| AT32F405 | 33.1 → 32.0 ms (−3%) | 7.80–7.87 → 7.36–7.47 ms | 2.05 → 1.90 ms | 60.3 → 57.3 ms | 13.9–14.0 → 13.4–13.5 ms |

The stack 24 bytes more, the flash 550–600 bytes. All tests both ways; the ESP32's board check the same. The AT32F405 gains least: there the SPI is the time (29.9 ms a whole screen). arm_can_tool on it, a walk through all forms: a whole screen 36.5 → 34.9 ms, focus 8.0–9.7 → 7.4–8.7 ms, the stack 4,064 bytes at most.

The STM32G0 over the day, a whole screen by DMA: 52.7 → 35.0 ms; a focus move 17.0 → 10.3 ms; the stack 4,284 → 3,892 bytes.

### The PY32F030: the bitmap and the bus, measured

A taller bitmap, two DMA buffers: 1 tile row 82.0 ms (display memory 1,215 bytes, stack 3,176), 2 tile rows 78.2 ms (1,710, 3,672), 4 tile rows 77.1 ms (2,700, 4,664). Little gained: the work left is per pixel (the glyphs' pixels, the colours of each pixel row), not per pass.

The bus, one tile row:

| bus | display memory | stack | whole screen | focus |
|---|---|---|---|---|
| DMA, 2 × 360 bytes, ping-pong | 1,215 | 3,176 | 82.0 ms | 21.4–22.5 ms |
| DMA, 1 × 360 bytes | 855 | 2,800 | 110.6 ms | 28.0–29.0 ms |
| the CPU to the SPI register, a tile (12 bytes) at a time, no buffer | 495 | 2,600 | 122.4 ms | 30.6–31.7 ms |
| DMA, 2 × 12 bytes, ping-pong a tile at a time | 519 | 2,624 | 138.5 ms | 34.3–35.3 ms |
| blocking (minimal-ui's SpiBus) | 855 | 2,976 | 139.2 ms | 34.5–35.5 ms |

- With two buffers the wire (28.8 ms of pixels at 24 MHz) is hidden behind the CPU: one buffer is slower by about that much. The CPU is the time: the polled DMA hardly waits, and a faster SPI would not help (24 MHz is SPI1's most, 48 MHz / 2).
- Without a buffer the CPU pays about 22 cycles a byte to feed the SPI register over the M0+'s peripheral bus; a DMA transfer of 12 bytes costs more to set up than it hides. A DMA channel pays with long transfers.
- Chosen for the PY32F030 (8 KiB RAM): one buffer of a pixel row, `DmaBus::single()`; two with the feature `pingpong`. Measured with the board's code: 110.6 ms, stack 2,836 bytes; ping-pong 82.1 ms, 3,240 bytes.
- The experiments were on throwaway branches, deleted after (2026-11-22); their results are the table above.

## After the plan: three controllers (2026-11-27)

The ST7789, the ILI9341 and the GC9A01, RGB444 and RGB565. The task, the choices and the steps: controllers-prompt.md and controllers-plan.md, removed after the work, in git at 14f2259. The measurements: below, Measured. DESIGN.md, The display, says how it is made.

- Step 1 (1a, 1b, 1c): the display as data (`display.rs`: controllers, panels, sequences, `init`, `clear`, `on`), the pixel format as a type (`PixelFormat`, `Rgb444`, `Rgb565`), RGB565. The clut became 16 entries of 4 colours in code order. Against the baseline of step 0 on the Nucleo, RGB444: the same frames, the times within 0.3 ms (code placement), the crate's symbols within a few bytes.
- Step 2, the side finding: the RGB444 expansion by tile, without bounds checks in its loop. A whole screen:

| board | DMA | blocking |
|---|---|---|
| STM32G0B1 | 34.9 → 32.6 ms | 71.5 → 65.8 ms |
| PY32F030 (one buffer; ping-pong) | 111.3 → 98.8 ms; 82.9 → 70.5 ms | 140.0 → 127.4 ms |
| AT32F405, demo | 32.0 → 31.8 ms | 57.2 → 55.6 ms |
| AT32F405, arm_can_tool | 34.9 → 34.6 ms | 61.5 → 59.9 ms |
| ESP32 | 23.1–24.2 → 22.4–23.4 ms | 35.1–36.1 → 32.4–33.4 ms |

  The ESP32's expansion alone: 8.0 → 5.2 ms. The same rewrite of the RGB565 expansion: no gain where the SPI runs; not kept.
- Step 3: the ILI9341 on the Nucleo, RGB565. 16 and 32 MHz without a fault seen, 8 MHz the default (the datasheet: 10 MHz). At 32 MHz 38.7 ms by DMA, as the ST7789 in RGB565. Rot90 right.
- Step 4: Adafruit's ILI9341 sequence the default; Espressif's kept beside it.
- Step 5: the GC9A01 on the Sunton ESP32-2424S012 (`boards/esp32c3`): the RAM 240 x 240, RGB444 right; by DMA 22.0 ms in RGB444, 27.5 ms in RGB565. The board check in RGB444: 39 frames, 0 differ.
- Also: the PY32F030's touch INT on PB5 works again (2026-11-27), touch by INT on.


### Measured

On the Nucleo: `tools/g0_bench.py`, its default keys, as docs/measuring.md says.

Step 0, the baseline (2b0b7f7), the Nucleo with the ST7789, RGB444:

| | DMA | blocking | no SPI |
|---|---|---|---|
| whole screen | 34.90–35.02 ms | 71.46–71.57 ms | 31.87–31.98 ms |
| focus move | 10.05–10.58 ms | 20.07–20.60 ms | |
| status row | 2.59 ms | 4.97 ms | |

Flash (release, `.text`) 48,320 bytes; the crate's symbols 16,468 bytes; `expand_row` 612 bytes; the menu's stack 916 bytes.

Step 1c (2026-11-23), RGB565 on the ST7789: a whole screen 38.60–38.71 ms DMA, 77.11–77.22 ms blocking, 24.65–24.76 ms no SPI; the SPI alone 28.9 ms (21.7 ms in RGB444). RGB444 against the baseline: +0.08 ms DMA, +0.17 ms no SPI, the cause not found; the crate's symbols 16,460 bytes. The RGB565 expansion by 4 colours of 2 bytes, two lookups a nibble: 1.7% slower, 148 bytes smaller; dropped.

Step 2 (2026-11-27, d125ec4 against 1c, 6659f2a), RGB444; a whole screen, the focus moved, the status row:

| board | bus | 1c | step 2 |
|---|---|---|---|
| Nucleo-G0B1RE, 64 MHz, SPI1 32 MHz | DMA | 34.90–35.02 ms (baseline) | 32.54–32.65 ms; focus 9.39–9.92 ms; status 2.43 ms |
| | blocking | 71.46–71.58 ms (baseline) | 65.78–65.89 ms; focus 18.55–19.05 ms; status 4.57 ms |
| | no SPI | 31.87–31.98 ms (baseline) | 26.16–26.27 ms |
| PY32F030, 48 MHz, SPI1 24 MHz | DMA, one buffer | 111.25–111.50 ms | 98.72–98.95 ms |
| | DMA, ping-pong | 82.79–83.03 ms | 70.42–70.65 ms; focus 18.83–19.88 ms; status 4.69 ms |
| | blocking | 139.85–140.09 ms | 127.31–127.55 ms |
| AT32F405, 216 MHz, SPI3 27 MHz | DMA | 32.00–32.03 ms | 31.79–31.82 ms; focus 7.31–7.42 ms; status 1.89 ms |
| | blocking | 57.17–57.20 ms | 55.57–55.60 ms; focus 12.98–13.08 ms |
| arm_can_tool, AT32F405 | DMA | 34.87–34.91 ms | 34.64–34.66 ms; focus 8.06–8.09 ms |
| | blocking | 61.47–61.50 ms | 59.88–59.91 ms; focus 13.92–13.96 ms |
| ESP32, 160 MHz, SPI3 40 MHz | DMA | 23.13–24.22 ms | 22.38–23.43 ms; focus 6.12–6.54 ms; status 1.69 ms |
| | blocking | 35.13–36.11 ms | 32.41–33.35 ms; focus 9.11–9.49 ms |
| | no SPI | 23.02–24.10 ms | 22.59–23.65 ms |
| | the expansion alone (`bench`) | 7.96–8.09 ms | 5.22–5.35 ms |

The Nucleo's 1c column is the baseline of step 0: 1c itself was within 0.3 ms of it. arm_can_tool has no `status 1`. `expand_row_444`: 608 → 492 bytes (thumbv6m), 668 → 592 (thumbv7em), 746 → 626 (Xtensa). `expand_row_565` by tile the same way, RGB565 on the Nucleo against 1c: no SPI 25.38–25.48 → 25.19–25.30 ms, blocking 77.70–77.81 → 77.77–77.88 ms, DMA 38.65–38.76 → 38.67–38.78 ms; not kept.

Step 3 (2026-11-27), the ILI9341 on the Nucleo, RGB565, 240 x 240: at 32 MHz 38.65–38.76 ms DMA, 77.70–77.81 ms blocking; at 8 MHz 120.64–120.73 ms and 142.74–142.85 ms.

Step 5 (2026-11-27), the GC9A01 on the Sunton, 40 MHz, 240 x 240:

| | blocking | DMA |
|---|---|---|
| RGB565 | 37.38–37.62 ms (SPI alone 31.5) | 27.53–27.59 ms (SPI alone 24.1; wire 23.0) |
| RGB444 | 29.99–30.21 ms (SPI alone 23.7) | 22.00–22.08 ms (SPI alone 18.3; wire 17.3) |
| RGB444, focus | 8.44–8.81 ms | 6.38–6.72 ms |
| RGB444, status row | 2.38 ms | 2.12 ms |

## After the plan: colour for state, touch as five keys (2026-12-06)

The focus (white on 2196F3) and the edit mode (white on F44336) differed by hue alone: against each other 1.2:1, the focus against the light screen 2.6:1, a compact button (1976D2) against the focus 1.5:1. A focus or edit change is a change of the tile map only: no border, no ring, as LVGL draws. Contrasts computed for the 2014 Material palette (LVGL's `lv_palette.c` and the accents), rounded to RGB444, 565 and 888, then tried on the PY32F030 with the author.

- The themes the crate's own: black, white and greys at rest (text, title on the screen's colour, compact button E0E0E0 or 424242, slider); Blue 800 (1565C0) and Blue 100 (BBDEFB) for the focus and the edit mode, swapped between the themes. Red left to the application. Lowest of the three formats: text 5.7:1, the focus against the screen and the button at rest 4.2:1, the edit apart from the focus 4.1:1; the light edit bar against the light screen 1.2:1, entered from the focus only. Tried first: near-black focus and a red edit (classic Mac's inversion); a blue focus over a blue compact button fails 3:1 in the light theme.
- mui_2bpp stays the reference: its themes under the feature `sim`, `sim::Mui2bpp`; `own.txt` and `demo.txt` again.
- Touch: people who tried the user interface changed values by a sideways drag. The touch boards: a tap `Select`; drags up and down `Move`, left and right `Step`, both held at the ends; the back swipe from the left edge. The same in either edit mode. The demo on `Edit::Select`; its walk and `tools/board_check.py` again; arm_can_tool keeps `Edit::UpDown`.
- Back's baseline the screen height minus 8 (232, 272, 312): at minus 3 the descent ran past the screen and cut the bar under the text.
- Open: the GIFs in OVERVIEW.md show the colours before; a mark for the edit mode; dark-theme frames among the crate's own.

## After the plan: the greys at rest (2026-12-08)

The compact button and the slider track at rest, E0E0E0 and 424242, nearly disappeared against the screen: APCA Lc 7.5 (light) and 8.5 (dark), below Lc 15, where a shape starts to disappear. A dark grey with white text was considered and dropped: no inversion at the focus, and the buttons heavier than the focus.

- CCC with black text, 666 with white (RGB444), chosen from the steps RGB444 has: the button against the screen Lc 17.2 and 21.9, the text on it 76.0 and 84.0, the button against the focus 42.2 and 48.1; the lowest of RGB888, 565 and 444. The focus inverts the text, black to white or white to black.
- Against the edit bar the button differs by hue alone: Lc 0 (light) and 7.8 (dark); STYLE.md, last section.
- Seen on the PY32F030's panel. `own.txt` and `demo.txt` again: 341 of 741 frames, only DDD to CCC, 999 to 888, EEE to DDD.
- A theme change is the author's: STYLE.md §9.2.

## After the plan: themes from files (2026-12-08)

A product wants its own colours, a day and a night variant, without a change of the crate; the crate's themes were tables in `build.rs`.

- Every theme a TOML file: `minimal-ui/themes/default.toml`, `themes/mui_2bpp.toml`. `tools/minimal-ui-theme` makes the cluts from it, a Rust file in git (`default.rs`, `mui_2bpp.rs`), by hand, not in the build: the blends of `build.rs` moved, unchanged; errors; warnings on low contrast (APCA Lc, the lowest of RGB888, 565 and 444), enforcing nothing.
- The crate includes `themes/default.rs`, or the file `MINIMAL_UI_THEME` names (the application's `.cargo/config.toml`): replaces light and dark, no third theme, no new API. `build.rs` only chooses the file; no build dependency. Measured on f514d12, `toml` as a build dependency instead: a clean build 0.85 s to 3.5 s (`toml` 1.2.3, with `serde_core`) or 2.8 s (`toml_edit` 0.25.21, parse only); not taken.
- The cluts bit-identical: all six against those of `build.rs` before; `own.txt`, `demo.txt` unchanged. The PY32F030: text 36408 bytes, on f514d12 and after.
- `sim::Mui2bpp` and the mui_2bpp cluts gone from the crate: `reference.rs` and `mui_test.rs` in `tests/mui_2bpp`, outside the workspace, mui_2bpp's colours by `MINIMAL_UI_THEME`, an application's path. Checked: the variable to the default theme fails the clut test; a change of the variable (in the shell or in `.cargo/config.toml`) or of the file rebuilds, no `cargo clean`.
- STYLE.md §9.2: advice for a theme of one's own, not enforced.
