# minimal-ui

Menus with anti-aliased text on a small colour display, in a few kilobytes of RAM. A `no_std` Rust crate for microcontrollers.

A 16-bit frame buffer for a 240 × 240 display takes 115,200 bytes of RAM. minimal-ui draws the same menus with 1,215 bytes:

- a 2 bpp bitmap of one tile row;
- a tile map: a 4-bit colour role for every 8 × 8 tile;
- a colour table (clut) per role, in flash.

This is the memory design of clut-dma, in software, for any MCU with an SPI.

## What it looks like

![arm_can_tool's menus: a mode, the startup services, the display, Chinese, about](docs/arm-can-tool-menu.gif)

The menus of arm_can_tool, a debugger, on the at32f405-app's 240 × 280 panel with its rounded corners: an option in its edit mode, a scroll group of checkboxes, the brightness, Chinese and back.

![The demo menu: a walk through its forms in English, then in Chinese](docs/py32f030_menu.gif)

The demo menu, after mui_2bpp's, in the layout of SKILL.md, on the PY32F030's whole panel, 240 × 280: a walk through its forms in English, the switch to Chinese, the same walk, and back.

The forms are constants. The values come from your state, by ids that are enums of yours, so a form can't name a value that doesn't exist:

```rust
const UI: Ui<State> = Ui {
    forms: &[Form {
        id: Page::Lamp,
        items: &[
            Item::Label { x: 8, y: 48, text: "LAMP" },
            Item::Label { x: 8, y: 80, text: "On" },
            Item::Check { x: 200, y: 80, id: Flag::On, text: "" },
            Item::Label { x: 8, y: 112, text: "Colour" },
            Item::Option { x: 128, y: 112, id: Sel::Colour, width: 96, options: &["Warm", "Cold"] },
            Item::Button { x: 48, y: 272, text: "Back", action: Action::Back, width: Width::Full },
        ],
    }],
    font: Font(&fonts::TEXT),
    icons: Font(&fonts::ICON_FONT),
    status: STATUS,
    line_tile_rows: 4,
};
const _: () = assert!(minimal_ui::check(&UI, &SCREEN)); // the layout, at compile time
```

The application calls the menu with a key and lends it its state:

```rust
let mut menu = Menu::new(&SCREEN, display, Memory { bitmap, map }, &UI);
loop {
    let key = buttons.next_key();               // yours: GPIO, encoder, UART
    if let Some(exit) = menu.update(key, &mut state)? {
        // an exit button was pressed: the display is yours until the next key
    }
}
```

There is no task, no executor and no allocation. Each call applies the event, draws, and returns.

## What it does

- **Fields:** labels, read-only texts, icons, buttons (go to, back, exit), checkboxes, radio buttons, option lines, numbers, bars, characters, choice screens, lists from the state, and scroll groups. These are the fields of mui (u8g2), in a new design.
- **Layout:** zones in whole tiles of 8 × 8 pixels: a status row of 24-pixel icons, the title, rows of 32 pixels (six on a 240 × 280 panel), the back row. On a panel with rounded corners, the status and back rows stay clear of the corners. Each icon has tiles of its own, so it can be coloured or flashed alone.
- **Edit modes:** select-to-change (for four or five keys, or touch), or up/down (for a rotary encoder or three keys), chosen at compile time.
- **Themes:** light and dark, switched at run time. Black, white and greys at rest; two blues, a dark one and a light one, for the focus and the edit mode. The focus and the edit mode differ by brightness, not by colour alone. A product can replace the colours with the product's own colours: a TOML file, which a tool turns into the colour tables, with a warning for low contrast.
- **Displays:** the ST7789, the ILI9341 and the round GC9A01, in RGB444 or RGB565, chosen by a type at compile time. A panel is the controller, its size, its offsets and an orientation: normal, flipped, or turned by 90 or 270 degrees. The start-up sequences are data, the manufacturers' code.
- **Fonts:** any language Noto Sans CJK SC covers, one user interface per language. A build step slims the font to the characters of your forms. Icons come from Material Symbols.
- **Checks at compile time:** the layout is checked by `check()`: the screen, the zones, a label running into its field's tiles, the paths through the forms. A mistake is a build error with a message.
- **Touch:** nothing to aim at, used as five keys. A tap selects the field with the focus; a drag up or down moves the focus; a drag left or right changes the value, faster when the drag is fast; a swipe from the left edge goes back (the crates `touch-nav` and `cst816t`). The rows need not be finger-sized.
- **Remote support:** the keys `nnsv` on a console move through the menu and print the screen as braille: a black and white bitmap, 2 × 4 pixels a character, which `tools/braille2pbm.py` turns back into a picture. `i` prints it in colour, as a PNM picture for a manual. Both are features of the crate (`view`, `image`): a firmware without them has no printing code.
- **Preview on the PC:** the same keys, with no board; `t` the dark theme.

## Measured

On the code of `027ed79`: the demo menu, the default build of each board, optimized for size (opt-level `"z"`), RGB444, a bitmap of one tile row. The Tang Nano 20K: a bitmap of two tile rows, in software and with clut_dma, its default. The method: docs/measuring.md.

### The time

| Board | Core | SPI | Screen | Whole screen | The wire | Focus move | Status row |
|---|---|---|---|---|---|---|---|
| STM32G0B1 | Cortex-M0+, 64 MHz | DMA, 32 MHz | 240 × 240 | 42.5–42.7 ms | 21.6 ms | 13.6–14.2 ms | 4.5 ms |
| AT32F405 | Cortex-M4F, 216 MHz | DMA, 27 MHz | 240 × 280 | 32.7 ms | 29.9 ms | 7.8–8.0 ms | 2.8 ms |
| PY32F030 | Cortex-M0+, 48 MHz | DMA, 24 MHz | 240 × 280 | 98.1–98.5 ms | 33.6 ms | 27.4–28.6 ms | 9.2 ms |
| ESP32-C3 | RISC-V, 160 MHz | DMA, 40 MHz | 240 × 240 | 28.5–28.6 ms | 17.3 ms | 8.8–9.5 ms | 3.5 ms |
| Tang Nano 20K, software | Cortex-M1, 54 MHz | 27 MHz | 240 × 240 | 73.7 ms | 25.6 ms | 21.6 ms | – |
| Tang Nano 20K, clut_dma | Cortex-M1, 54 MHz | 27 MHz | 240 × 240 | 29.2 ms | 25.6 ms | 8.7–9.6 ms | – |
| Tang Nano 20K, software | GoRV32, 24 MHz | 12 MHz | 240 × 240 | 130.0 ms | 57.6 ms | 37.3 ms | – |
| Tang Nano 20K, clut_dma | GoRV32, 24 MHz | 12 MHz | 240 × 240 | 59.4 ms | 57.6 ms | 16.2–17.5 ms | – |

- A whole screen: the start, home, refresh. A focus move: next, prev. The status row: a change of its icons, three tile rows. The Tang Nano's keys have no status change.
- The wire: the bytes of a whole screen's pixels × 8 / the SPI clock. A whole screen takes at least the wire.
- A range: several keys of a kind, over three runs. One figure: the same in every run.

### The memory

| Board | Display memory | `Menu` | The menu's stack | RAM in all | Firmware |
|---|---|---|---|---|---|
| STM32G0B1 | 1,215 B | 176 B | 900 B | 2,291 B | 36,384 B |
| AT32F405 | 1,215 B | 176 B | 804 B | 2,195 B | 35,984 B |
| PY32F030 | 1,215 B | 176 B | 904 B | 2,295 B | 36,408 B |
| ESP32-C3 | 1,215 B | – | 728 B | – | 134,512 B, the image |
| Tang Nano 20K, Cortex-M1, software | 1,350 B | 152 B | 944 B | 2,446 B | 26,570 B |
| Tang Nano 20K, Cortex-M1, clut_dma | 1,350 B + cluts 256 B | 160 B | 848 B | 2,614 B | 26,542 B |
| Tang Nano 20K, GoRV32, software | 1,350 B | 152 B | 748 B | 2,250 B | 29,208 B |
| Tang Nano 20K, GoRV32, clut_dma | 1,350 B + cluts 256 B | 160 B | 700 B | 2,466 B | 29,080 B |

- The display memory: what the application lends the menu, the bitmap and the tile map (495 bytes for one tile row, 990 for two) and the bus's buffers (two pixel rows, 720 bytes; on the Tang Nano one, 360). With clut_dma also the cluts, 256 bytes, in the RAM clut_dma reads. The demo's About form shows this figure as VRAM, in KB of 1024 bytes, rounded to a tenth: 1,215 bytes read 1.2 KB.
- `Menu`: the menu itself, the bus included. The crate has no statics of its own. The ESP32-C3 prints it at its start, before its USB console opens: not seen.
- The menu's stack: the most a call into the menu takes below the caller, over the demo's keys, with the feature `view`; the most of three runs.
- The firmware: the whole program in flash, on the ESP32-C3 its image. The Tang Nano has no flash: the code, its constants and the fonts, loaded into the RAM of the soft core. The GoRV32 holds firmware, display memory and stack in 32 KiB of on-chip RAM, English only.
- Of the firmware: the crate's code 12.7 to 13.1 KiB on the Cortex-M boards, 14.8 to 15.3 KiB on the GoRV32, 16.9 KiB on the ESP32-C3; the fonts 11.1 KiB for the demo in English and Chinese, 7.4 KiB in English only on the Tang Nano; the forms and their texts at most 2.7 KiB.

### An application: arm_can_tool

The menus of arm_can_tool, 34 forms in English and Chinese, on the AT32F405: a whole screen 37.6 ms, a focus move 9.3–9.4 ms. RAM: display memory 1,215 bytes, `Menu` 176, the menu's stack 1,004 over a walk through all its forms, 2,395 bytes in all. Firmware 54,452 bytes: the crate's code 13,432, the fonts 21,403 (99 Chinese characters), the forms and their texts at most 8,157.

### What the measurements say

| Finding | Measured | On the code of |
|---|---|---|
| The wire sets the floor. Choose the SPI clock and the pixel format first. | the tables above: the AT32F405 32.7 ms for a wire of 29.9 | `027ed79` |
| RGB444 over RGB565: a quarter fewer bytes. | a whole screen, DMA: the STM32G0 41.9 ms in RGB444, 64.2 in RGB565; the ESP32-C3 30.7 and 35.9 | `fe05110`, `8be5f76` |
| DMA with two buffers: drawing and sending overlap only with two. | the PY32F030, a whole screen: blocking 156.4 ms, DMA with one buffer 126.4, with two 97.8; the second buffer 360 bytes of RAM | `d417694` |
| At opt-level `"z"` a HAL's byte loop can make a blocking bus 4 times DMA. | the STM32G0, a whole screen: blocking 178.0 ms, the SPI alone 138.1 for a wire of 21.6; DMA 41.9 | `d417694`, `fe05110` |
| Optimizing for speed pays on a slow core; on a fast one the wire is the time. | a whole screen, size against speed, and the firmware's growth: the STM32G0 41.9 against 31.2 ms, 11.6 KiB; the PY32F030 97.8 against 69.2 ms, 18.4 KiB; the ESP32-C3 30.7 against 21.6 ms, 24.0 KiB; the AT32F405 32.7 against 31.7 ms, 19.1 KiB | `fe05110`, `d417694`, `8be5f76` |
| Optimizing for speed: the whole firmware at opt-level 3, not the crate alone: the menu's generic code compiles in the application's crate. | – | – |
| clut_dma saves the CPU too: within 4 ms of the wire. | the tables above: 2.5 times software on the Cortex-M1, 2.2 times on the GoRV32 | `027ed79` |
| clut_dma with two tile rows in ping-pong, not a bitmap of the whole screen: the CPU draws the next tile row while clut_dma sends. | the Cortex-M1: two tile rows 29.4 ms, the whole screen 36.7 | `d417694` |
| The GoRV32 optimized for speed does not fit. | 32 KiB overflowed by 5,018 bytes | `027ed79` |
| In Embassy, the menu in a task of its own. | the STM32G0: a 1 ms task at higher priority within 13 µs of its time; in the same executor as the menu, 42 ms late | `fe05110` |

## Getting started

- **A user interface on the PC:** copy `template/`, set the two paths in its `Cargo.toml`, and run `cargo run -- n s v`. [SKILL.md](SKILL.md) goes through it step by step, and is written so an agent can design the menu for you; [STYLE.md](STYLE.md) is the style guide it applies: the structure of the menu, which field to use, the words, confirmations, languages.
- **On a board:** `boards/stm32g0`, the Nucleo-G0B1RE (embassy-stm32): the representative target, a small Cortex-M0+ as the crate is meant for. `boards/esp32` (esp-hal) is the convenient first board: no probe needed, flashed over USB, but with RAM to spare. Both have a blocking, a DMA and an Embassy variant. The STM32G0 board also drives an ILI9341 (`--features ili9341`) and the ST7789 in RGB565 (`--features rgb565`). Also `boards/at32f405` (registers only, touch; the demo menu, or with `--features template` the template), `boards/arm-can-tool` (the menus of a debugger, on the same board), `boards/py32f030` (8 KiB RAM, touch, a serial console) and `boards/esp32c3`, the Sunton ESP32-2424S012 with its round GC9A01 (esp-hal, touch, the console on the board's USB).
- **The display:** an ST7789, ILI9341 or GC9A01, on any `embedded-hal` SPI device and DC pin, or a DMA bus of your HAL (the `Bus` trait). `Display::new(bus, panel, Rgb444)`, then `init(sequence)`, `clear()`, `on()`.

[INTENT.md](INTENT.md) says what the crate is for, [DESIGN.md](DESIGN.md) how it is made, and [AGENTS.md](AGENTS.md) how to work on it.

## Status

Not published. It is tested against the C reference frames of mui_2bpp (the forms of its `mui_test`) and the demo menu against its own frames, on the PC; the demo menu also on the STM32G0, ESP32 and ESP32-C3 (GC9A01) boards; the ILI9341 checked by eye; the AT32F405 and PY32F030 boards run the demo on a taller screen, checked by eye. The demo menu keeps mui_2bpp's layout (a 16-pixel status row, 20-pixel icons); a new user interface takes the layout above.

## Licence

MIT-0 (MIT No Attribution). The fonts are under the SIL Open Font License 1.1 (Noto Sans CJK) and the Apache License 2.0 (Material Symbols); see `fonts/`.
