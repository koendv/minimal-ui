# minimal-ui: the guide for an agent

A Rust `no_std` crate: menus with anti-aliased text on an ST7789, ILI9341 or GC9A01 display, in a few kilobytes of RAM, by the clut-dma memory design (2 bpp bitmap, tile map, clut). INTENT.md says why, DESIGN.md how, OVERVIEW.md what it does and measures.

**To write a user interface, read SKILL.md and start from `template/`.** You need nothing else from this repository.

## The repository

| path | |
|---|---|
| `minimal-ui/` | the crate, the sources only, as published: `src/menu.rs` (the menu), `ui.rs` (forms, items, `App`), `check.rs`, `clut.rs` (the clut, the pixel formats `Rgb444`, `Rgb565`, the expansions), `display.rs` (the bus, the request and the software engine, the controllers, the panels, the start-up sequences), `print.rs` (braille, PNM); `sim.rs`, feature `sim` (std): the PC model of the display controller, `preview()`; `themes/`: the theme files, `default.toml` and `mui_2bpp.toml`, and their cluts, `default.rs` and `mui_2bpp.rs`, made by `tools/minimal-ui-theme` |
| `minimal-ui-demo/` | not published: `demo/forms.rs`, the demo menu, after mui_2bpp's, a full example, its frames the crate's own; `demo/arm_can_tool.rs`; `tests/`, the tests of the crate against the references; `examples/preview.rs`; `examples/rtl_requests.rs`, the requests for clut-dma's RTL testbench (docs/measuring.md) |
| `tools/minimal-ui-fonts/` | the fonts: a port of mui_2bpp's fontconv.py, and the build step; published with the crate, as every user interface needs it |
| `tools/minimal-ui-theme/` | the themes: a TOML file to its cluts, a Rust file, the contrasts checked; run by hand, not in the build |
| `tests/mui_2bpp/` | the tests against mui_2bpp's C frames and bytes (`reference.rs`, `mui_test.rs`), in mui_2bpp's colours, named by `MINIMAL_UI_THEME` as an application names its theme; not in the workspace |
| `template/` | a user interface on the PC, to copy |
| `boards/stm32g0`, `boards/esp32` | firmware for the boards, blocking, DMA and Embassy; not in the workspace. The Nucleo-G0B1RE is the representative target, the ESP32 the convenient first board |
| `boards/at32f405` | the at32f405-app debugger board: AT32F405 by its registers, the whole 240 × 280 panel, touch (`src/touch.rs`, CST816T); `at32f405-app-registers.txt`, the registers of the board's own firmware as reference |
| `boards/py32f030` | the author's PY32F030 board (8 KiB RAM): py32f0xx-hal, DMA bus, touch by I2C on GPIO (`src/i2c.rs`), the console on USART1 (TX PB6, RX PB7) |
| `boards/esp32c3` | the Sunton ESP32-2424S012: ESP32-C3, the round GC9A01 240 × 240, esp-hal, DMA bus, RGB565 or RGB444; the console on the C3's USB Serial/JTAG; touch (CST816D on I2C0, INT GPIO0, RST GPIO1) as navigation |
| `boards/tang_nano_20k` | the Tang Nano 20K builds of clut-dma: the Gowin Cortex-M1 (`src/m1.rs`, 54 MHz) and the GoRV32 (`src/rv.rs`, 24 MHz, 32 KiB On-Chip RAM for everything, English only), the ST7789 on clut-dma's spi_lcd (`src/bus.rs`), RGB444; the colours expanded in software, or by clut_dma with the feature `clut-dma` |
| `touch-nav/`, `cst816t/` | touch as navigation (tap, drag, back swipe), and the CST816S/T/D driver; minimal-ui depends on neither |
| `tests/ref/` | the C references (mui_2bpp) the frames are compared with |
| `tools/board_check.py` | the demo on a board against the reference frames |
| `tools/board_bench.py` | the menu's stack on a board, as docs/measuring.md says: the demo's keys, or arm_can_tool's walk through all its forms |
| `docs/measuring.md` | how the RAM, the stack, the flash and the times are measured |
| `tools/fpga_bench.py` | the Tang Nano 20K: the firmware loaded into the soft core with openocd, the keys sent, the console printed |
| `tools/braille2pbm.py` | the braille of `view` as a black and white bitmap (PBM), to look at or OCR |
| `tools/arm-can-tool-gif` | the GIF of arm_can_tool's menus in OVERVIEW.md: `cargo run --release -- frames && python3 gif.py frames ../../docs/arm-can-tool-menu.gif` |
| `tools/demo-gif` | the GIF of the demo menu in README.md and OVERVIEW.md, on the PY32F030's panel: `cargo run --release -- frames && python3 ../arm-can-tool-gif/gif.py frames ../../docs/py32f030_menu.gif` |

## The commands

- `cargo test --workspace`: all frames against the references, the checks, the console; scroll groups in all their states against the same rows as plain items (`tests/scroll.rs`).
- `cargo test -p minimal-ui-demo --features clut-dma`: the same tests through the passes of the feature `clut-dma` (ping-pong with a bitmap of two tile rows, `Bus::start()`), and the requests against the rules of clut_dma (`tests/pass.rs`).
- `cd tests/mui_2bpp; cargo test`, and with `--features clut-dma`: the tests against mui_2bpp, in its colours; not part of `cargo test --workspace`.
- `cd tools/minimal-ui-theme; cargo run -- -o ../../minimal-ui/themes/default.rs ../../minimal-ui/themes/default.toml`: the default theme's cluts anew, after a change of `default.toml`; the same for `mui_2bpp`. The `.rs` is in git; nothing checks it against its `.toml`.
- `cargo fmt -p minimal-ui -p minimal-ui-fonts -p minimal-ui-theme -p cst816t -p touch-nav`, and with `--check`: the formatting of these five crates (`rustfmt.toml`). The rest of the repository (minimal-ui-demo with its forms, the boards, the template, the tools) keeps its hand style, one form item a line: no `cargo fmt --all`, no `cargo fmt` in the boards.
- `MINIMAL_UI_BLESS=1 cargo test --test own`: write new reference frames of minimal-ui's own screens, after looking at them; `--test demo`, of the demo menu (`tests/ref/data/demo.txt`, the PNM in `target/demo/`), which `tools/board_check.py` compares too.
- `cargo run --example preview -- n n s v`: the demo menu, as braille.
- The STM32G0: `cd boards/stm32g0; cargo build --release`; flash with `probe-rs download --chip STM32G0B1RETx`. `--features rgb565`: the ST7789 in RGB565. `--features ili9341`: an ILI9341 240 × 320 on the same pins (LED for BLK), RGB565, SPI1 at 8 MHz; `SPI_MHZ=32` at build time sets the clock; `espressif` the other sequence. The console, a key a character on every board: `n p s u d h r` next, prev, select, up, down, home, refresh; `1`, `2` the status changes of the demo; `t` the theme; `v` braille, `i` PNM with the features `view` and `image`.
- The ESP32: `. ~/export-esp.sh; cd boards/esp32; cargo build --release`; flash with espflash.
- The AT32F405: `cd boards/at32f405; cargo build --release` (the demo menu; `--features template`: the template's user interface, its status row of 24 pixels and 24-pixel icons); flash with `probe-rs download --chip AT32F405RCT7` (a CMSIS-DAP probe), or with arm-none-eabi-gdb on Black Magic Debug (`target extended-remote :2000`, `load`, `kill`). Console: USART1 at 115200. Flashing overwrites the board's UF2 bootloader. If a bad build locks out the debug port: hold BOOT0, press reset.
- The Sunton ESP32-C3: `cd boards/esp32c3; cargo build --release` (Rust 1.97.1, riscv32imc, by its rust-toolchain.toml); flash with `espflash flash --chip esp32c3 --port /dev/ttyACM0`. Console: the board's USB, `/dev/ttyACM0`. `--features rgb565`: RGB565 (else RGB444); `blocking`: the blocking bus; `espressif`: the other sequence (the panel black with it); `flip`: the panel flipped; `round`: the demo menu adapted to the round panel by SKILL.md and STYLE.md (`src/round.rs`); `stack`: the stack's high-water mark after each line.
- The PY32F030: `cd boards/py32f030; cargo build --release` (DMA, two buffers in ping-pong, the feature `pingpong` by default; one buffer with `--no-default-features`); flash with `probe-rs download --chip PY32F030x8`. Console: USART1, TX PB6, RX PB7, 115200 baud, through a USB serial adapter (here `/dev/ttyUSB0`, a CH340).
- The Tang Nano 20K: the bitstream of clut-dma loaded into the FPGA's SRAM (`openFPGALoader -b tangnano20k` with `fpga/tang_nano_20k_arm/impl/pnr/clut_m1.fs` or `fpga/tang_nano_20k_riscv/impl/pnr/clut_rv.fs`); `cd boards/tang_nano_20k; cargo build --release` (the Cortex-M1, `thumbv6m-none-eabi`) or with `--target riscv32imc-unknown-none-elf` (the GoRV32); load and run with `tools/fpga_bench.py m1|rv ELF KEYS` (openocd, the probe on JTAG). Console: the board's USB serial, `/dev/ttyUSB1`, 115200 baud. `clut-dma`, the default: the colours expanded by clut_dma, the requests counted before each done line (with two tile rows ping-pong); `--no-default-features`: the colours expanded in software; `full`: a bitmap of the whole screen (the Cortex-M1); `zh`: Chinese (the Cortex-M1); `bench`: the stack's high-water mark after each line; `view`, `image`: braille and PNM (the Cortex-M1; the GoRV32 too small).
- The board check: build with `--features stream,image`, flash, then `tools/board_check.py PORT`. On the Nucleo, also set `BOARD_RESET="probe-rs reset --chip STM32G0B1RETx"`. On the Sunton (RGB444, its default; `stream` takes no other): `BOARD_Y_OFFSET=0` (the screen at RAM row 0, not 20) and `BOARD_RESET="espflash reset --chip esp32c3 --port /dev/ttyACM0"`.

## The rules

- clut-dma, mui_2bpp and its demo are read only: they are the references.
- Nothing goes to GitHub or crates.io without the author's word.
- No dates in the markdown files but PLAN.md, the log: a measurement names the release it was measured on; a change carries no date, git records it.
- README.md is the author's: agents do not write or edit it; when a change makes it outdated, say what is outdated. Everything else is written by agents, OVERVIEW.md (the overview for people: what it does, how it looks, what it measures) included.
- Design questions are discussed first; code follows after agreement.
- On a performance question, measure first.
- Figures from an agreed measurement go into the documents without a second approval; code and design changes keep the gate.
- Pins, wiring and clocks are agreed before they are used.
