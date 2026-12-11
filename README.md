# minimal-ui

_Anti-aliased colour menus in 2.1–2.6 KiB of RAM, written as typed Rust forms._

https://github.com/user-attachments/assets/ae15c07f-eb3f-47e3-9349-e38f071a641d

PY32F030, 48 MHz, ST7789, 240 × 280. 2.2 KiB RAM used.

minimal-ui is a no_std Rust library for anti-aliased menus on small processors and small SPI displays with an ST7789, ILI9341 or GC9A01 controller. The crate depends only on embedded-hal 1.0.

The demo shown in the video:

- PY32F030, 64 KiB flash, 8 KiB RAM.
- 4 forms in English, 4 forms in Chinese.
- RAM: 1215 bytes display memory (VRAM on the _About_ form), 176 bytes menu, 904 bytes stack, 2295 bytes total.
- Flash: 27086 bytes for the menu, 36408 bytes total.

| Board | Whole screen refresh | Focus move |
|---|---|---|
| STM32G0B1, Cortex-M0+ 64 MHz, SPI 32 MHz, 240 × 240 | 42.7 ms | 14.2 ms |
| PY32F030, Cortex-M0+ 48 MHz, SPI 24 MHz, 240 × 280 | 98.5 ms | 28.6 ms |
| AT32F405, Cortex-M4F 216 MHz, SPI 27 MHz, 240 × 280 | 32.7 ms | 8.0 ms |
| ESP32-C3, RISC-V 160 MHz, SPI 40 MHz, 240 × 240 | 28.6 ms | 9.5 ms |

The demo menu, RGB444, SPI with DMA, optimized for size. The slowest of three runs. [Results](OVERVIEW.md#measured), [method](docs/measuring.md).

## Architecture

A frame buffer stores an RGB colour for every pixel.
A frame buffer for 240 × 280 pixels in RGB565 takes 134400 bytes of RAM.
minimal-ui stores three smaller things instead:

- **2 bits per pixel bitmap**: each pixel is 0..3: no ink, ⅓ ink, ⅔ ink, ink
- **8×8 tile map**: each 8×8 tile has a 4-bit _role_: status, title, content, focus, edit, button, ...
- **colour look-up table**: 16 roles, each role has 4 RGB colours: background, ⅓ foreground + ⅔ background, ⅔ foreground + ⅓ background, foreground

The bitmap and the tile map hold from one row of tiles, for the least RAM, up to the whole screen. With a buffer of one tile row, the menu draws the screen one tile row (eight pixel rows) at a time, from the forms in flash. For a screen 240 pixels wide, one tile row takes 480 bytes of bitmap and 15 bytes of tile map. The DMA bus adds two buffers of one pixel row each: 720 bytes in RGB444. The colour look-up table is in flash.

A pixel says only how much ink the pixel has, and the tile says which colour the ink is.
A menu is mostly text. Four levels of ink are enough for anti-aliasing text. The font provides the anti-aliasing information.

Expansion: `pixel value + tile's role + colour look-up table → RGB → SPI`

A utility `tools/minimal-ui-theme` calculates the colour look-up table once, before the build. There are no run-time colour calculations. The same utility can be used to make custom colour themes.

Moving focus changes the colour roles of two fields. The pixels of the text stay the same. The menu redraws and sends only a single span of tile rows, from the old focus to the new focus.

Applications define menus as typed Rust constants, checked at compile time.

## Budget

[arm_can_tool](https://github.com/koendv/arm_can_tool), the menu of a debugger, on an AT32F405:

- 34 forms: 17 per language, in English and Chinese
- Font: Noto Sans CJK SC, 24 px. The flash contains only the characters used: 5.2 KiB for 95 ASCII characters, 13.8 KiB for 99 Chinese characters, 143 bytes per Chinese character.
- 53 KiB flash, RAM: 2.3 KiB for the menu, 3.8 KiB for the whole firmware.
- Screen update worst case 38.3 ms.

[Detailed data](docs/arm-can-tool-stats.md)

## Code

Code to pass pushbuttons or touches to the menu:

```rust
loop {
    let key = buttons.next_key();
    menu.update(key, &mut state)?;
}
```

A menu form, as written by an AI agent:

```rust
Form { id: Page::Lamp, items: &[
    Item::Label { x: 8, y: 48, text: "LAMP" },
    Item::Label { x: 8, y: 80, text: "On" },
    Item::Check { x: 200, y: 80, id: Flag::On, text: "" },
    Item::Button { x: 8, y: 272, text: "Back", action: Action::Back, width: Width::Full },
]}
```

There is no task, no executor and no allocation. Input is a small set of events: next, previous, select, up, down, back and home from keys; tap and drag from a touch screen. The touch input is tested with the CST816T and CST816D touch controllers.

## Getting started

Goal: The agent designs the user interface. The developer does not need to know the details of the crate.

The crate is not on crates.io. Add the crate to the application's Cargo.toml by git:

```toml
[dependencies]
minimal-ui = { git = "https://github.com/koendv/minimal-ui" }

[build-dependencies]
minimal-ui-fonts = { git = "https://github.com/koendv/minimal-ui" }
```

The application's build.rs converts the fonts. The build step keeps only the characters the forms use. Copy build.rs from template/. The first build downloads the fonts once, into ~/.cache/minimal-ui.

The repo contains:

- **AGENTS.md**: the repository, the commands and the rules.
- **SKILL.md**: a step-by-step recipe for agents.
- **STYLE.md**: the rules for what a good menu looks like.
- **`template/`**: a starting point.
- **a preview on PC**: the same menu as the board.

The style guide allows an AI agent to check the menu has a consistent style.

```
Do not generate, first discuss.
Build a working Rust firmware application using minimal-ui. Follow AGENTS.md and SKILL.md, and start from template/.
Board is WeAct STM32F411, SPI display is ST7789 240 × 320, and console uses USB serial. Use hardware SPI for the display. Use the onboard LED. Start on a single page titled BLINK LED with one setting, Rate. Rate setting choices are Off, 1 per second, 2 per second, and 4 per second, with Off as the default. Use a timer, duty cycle 50%, for the LED so blinking continues while the console waits for input. Debounce the onboard USER key. Pressing the USER key moves to the next rate, in circular fashion. Apply each change immediately.
Using the console, press n to move to the next rate and p to move to the previous one. n and p wrap, like the USER key.
Assess feasibility. List any missing hardware details. Propose display wiring and ask for confirmation.
Show me a preview of the menu. Always ask before flashing the board.
Walk through all settings and use the console screendump to test the firmware on the board.
Ask the user to confirm what you cannot see, e.g. LED blink rates.
Is my intent clear?
```

Refine the prompt until intent is clear. Next:

```
Do any questions remain?
```

Data is better than inference. Next:

```
Do you need more data?
```

Then:

```
proceed.
```

## Preview

![animated gif](docs/py32f030_menu.gif)

Run the menu on your PC. Example: a black and white screendump:

```
$ cd minimal-ui-demo/
$ cargo run --example preview -- n n s v
```

where the arguments `n n s v` are: next, next, select, view.

A colour image:

```
$ cd minimal-ui-demo/
$ MINIMAL_UI_PNM=. cargo run --example preview -- i
$ gimp image-01.pnm
```

A command overview:

```
$ cargo run --example preview -- --help
```

On a real device, screendump is an optional console feature. Screendump gives:

- an agent feedback from code running on the actual device
- a user remote support over slow modem links

## Hardware

A companion project implements the colour expansion in Verilog, on an FPGA, as an Arm or RISC-V peripheral device: [clut-dma](https://github.com/koendv/clut-dma). The device reads the bitmap from RAM using DMA, applies colour, sends the RGB to the SPI device, and interrupts the processor when finished.

With clut-dma, hardware expands the colours and streams pixels over SPI: on the Cortex-M1, an update of the whole screen is 2.5 times faster than in software.

With clut-dma, the bitmap holds two tile rows or the whole screen.

- A bitmap of two tile rows uses the least RAM and gives the fastest update. The processor draws one tile row while clut-dma sends the other, and polls clut-dma between tile rows. Using interrupts, clut-dma interrupts the processor once per tile row: 30 times for 240 × 240 pixels, about once a millisecond.
- A bitmap of the whole screen takes 17325 bytes for 240 × 280 pixels. The processor draws the whole bitmap once, then clut-dma sends the screen in one SPI write. Using interrupts, clut-dma interrupts the processor once at the end, so other tasks can run for about 26 ms.

On the Cortex-M1 at 54 MHz, 240 × 240 pixels, SPI at 27 MHz: an update of the whole screen takes 29.4 ms with a bitmap of two tile rows, 36.7 ms with a bitmap of the whole screen.

## AI

This crate has been developed using an AI agent.

For [comparison](docs/u8g2-comparison.md), the same menu written twice: once manually in C, once agent-generated in Rust.

## Conclusion

This project turned assumptions into measurements:

1. A colour menu fits a small microcontroller. The demo runs on a PY32F030 at 48 MHz with 64 KiB flash and 8 KiB RAM. The menu in English and Chinese uses 2295 bytes of RAM. The whole firmware takes 36408 bytes of flash. A focus move takes 28.6 ms: below the 100 ms limit for a response that feels immediate.
2. A menu needs no full frame buffer. A frame buffer for 240 × 280 pixels in RGB565 would take 134400 bytes. In minimal-ui, the menu takes only 2295 bytes of RAM, display memory included.
3. Two bits per pixel are enough for anti-aliased menu text. A Chinese character at 24 pixels, with anti-aliasing, takes about 143 bytes of flash. The flash holds only the characters the forms use.
4. The hardware extension offloads CPU work. With clut-dma, on a GoRV32 RISC-V core at 24 MHz, an update of the whole screen takes 59.4 ms. In software, the same update takes 130.0 ms. Both measurements ran on a Tang Nano 20K FPGA, with 240 × 240 pixels and SPI at 12 MHz.

## Licence

Commercial use of the code is allowed without attribution. The fonts in the firmware keep their own licences.

- MIT No Attribution (MIT-0) for the project’s own code and documentation.
- Apache License 2.0 (Apache-2.0) for the Material Symbols Outlined font.
- SIL Open Font License 1.1 (OFL-1.1) for the Noto Sans CJK SC font.

## Links

- The PY32F030 board is available as a [jlcpcb project](https://oshwlab.com/koendv/project_naxnomsv). [Schematic and PCB](docs/py32f030).
- [clut-dma](https://github.com/koendv/clut-dma) hardware acceleration for minimal-ui
- [u8g2 clut branch](https://github.com/koendv/u8g2/tree/clut) u8g2 in colour

