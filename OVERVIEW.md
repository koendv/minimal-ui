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

![The oscilloscope example: a trace beside a column of fields, stopped, running, stopped](docs/oscilloscope.gif)

The oscilloscope example (`tests/oscilloscope`): a picture beside the menu, at 8 bpp, 280 × 240 in landscape on the at32f405-app's panel. Stopped, then running: a sine and its harmonic, their phase moving; V/div from 1V to 5V while running; then stopped again. The trace anti-aliased throughout. Only the rows of the trace are sent: the smaller the trace, the more frames a second.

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
let mut menu: Menu<'_, _, _, _, 2> = Menu::new(&SCREEN, display, Memory { bitmap, map }, &UI); // 2 bpp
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
- **Depths:** 2 bpp for the least RAM: a bitmap of tile rows, a tile map, a clut per role. 4 and 8 bpp for a picture in colours: the menu drawn in strips of pixel rows through a CLUT of 16 or 256 colours. The forms are the same at every depth.
- **Pictures:** a region of the screen the application draws, beside the menu: a graph, a gauge, a trace. Lines, rounded boxes, arcs and text, anti-aliased or solid, from minimal-draw. At 8 bpp in the colours of the application's theme, at 4 bpp in the text and focus colours, at 2 bpp in the text colour.

## Measured

On the code of `5235a99`: the demo menu, the default build of each board, optimized for size (opt-level `"z"`), RGB444, a bitmap of one tile row. The Tang Nano 20K: a bitmap of two tile rows, in software and with clut_dma, its default. The method: docs/measuring.md.

### The time

| Board | Core | SPI | Screen | Whole screen | The wire | Focus move | Status row |
|---|---|---|---|---|---|---|---|
| STM32G0B1 | Cortex-M0+, 64 MHz | DMA, 32 MHz | 240 × 240 | 41.5–41.7 ms | 21.6 ms | 13.4–14.0 ms | 4.4 ms |
| AT32F405 | Cortex-M4F, 216 MHz | DMA, 27 MHz | 240 × 280 | 32.7 ms | 29.9 ms | 7.8–8.0 ms | 2.8 ms |
| PY32F030 | Cortex-M0+, 48 MHz | DMA, 24 MHz | 240 × 280 | 97.6–98.0 ms | 33.6 ms | 27.3–28.6 ms | 9.1 ms |
| ESP32-C3, at `d5e675d` | RISC-V, 160 MHz | DMA, 40 MHz | 240 × 240 | 27.9–28.3 ms | 17.3 ms | 8.9–9.7 ms | 3.5 ms |
| Tang Nano 20K, software | Cortex-M1, 54 MHz | 27 MHz | 240 × 240 | 72.1 ms | 25.6 ms | 21.1 ms | – |
| Tang Nano 20K, clut_dma | Cortex-M1, 54 MHz | 27 MHz | 240 × 240 | 29.3 ms | 25.6 ms | 8.7–9.6 ms | – |
| Tang Nano 20K, software, at `65a477e` | GoRV32, 24 MHz | 12 MHz | 240 × 240 | 134.5 ms | 57.6 ms | 38.6 ms | – |
| Tang Nano 20K, clut_dma, at `65a477e` | GoRV32, 24 MHz | 12 MHz | 240 × 240 | 59.7 ms | 57.6 ms | 16.3–17.7 ms | – |

- A whole screen: the start, home, refresh. A focus move: next, prev. The status row: a change of its icons, three tile rows. The Tang Nano's keys have no status change.
- The wire: the bytes of a whole screen's pixels × 8 / the SPI clock. A whole screen takes at least the wire.
- A range: several keys of a kind, over three runs. One figure: the same in every run.
- The ESP32-C3 at `d5e675d`: CS raised after each DMA transfer, a pixel row each (with CS held low for good the panel froze once, the oscilloscope running): a whole screen 0.5 ms slower than at `5235a99`, a focus move up to 0.5 ms.

### The Tang Nano 20K at 2, 4 and 8 bpp

On the code of `0e84e72`, clut-dma `567cd42`: the demo menu on both cores, software and clut_dma on the same bitstream. 2 bpp a bitmap of two tile rows; 4 and 8 bpp strips of 8 pixel rows, with clut_dma two in ping-pong. 240 × 240 in RGB444. With clut_dma at 4 and 8 bpp the bytes on the wire are the PC's, every key of a 43-key walk, both cores (`tools/fpga_wire.py`).

| Core | SPI | Depth | Whole screen, software | Whole screen, clut_dma | The wire | Focus move, software | Focus move, clut_dma |
|---|---|---|---|---|---|---|---|
| Cortex-M1, 54 MHz | 27 MHz | 2 bpp | 72.1 ms | 29.2 ms | 25.6 ms | 21.1 ms | 8.7–9.6 ms |
| Cortex-M1, 54 MHz | 27 MHz | 4 bpp | 72.5 ms | 28.3 ms | 25.6 ms | 21.1 ms | 7.9–8.1 ms |
| Cortex-M1, 54 MHz | 27 MHz | 8 bpp | 72.0 ms | 26.7 ms | 25.6 ms | 20.7 ms | 7.3–7.6 ms |
| GoRV32, 24 MHz | 12 MHz | 2 bpp | 134.5 ms | 59.7 ms | 57.6 ms | 38.6 ms | 16.3–17.7 ms |
| GoRV32, 24 MHz | 12 MHz | 4 bpp | 124.9 ms | 59.3 ms | 57.6 ms | 36.1 ms | 16.2–16.5 ms |
| GoRV32, 24 MHz | 12 MHz | 8 bpp | 125.7 ms | 59.1 ms | 57.6 ms | 35.8–35.9 ms | 16.2–16.5 ms |

- 2 bpp as in the table above, within 0.1 ms: the bitstreams with 4 and 8 bpp change nothing there.

The memory at 4 and 8 bpp, as the memory table below (2 bpp there), on the same code: the menu's stack the most of three runs of the walk, the same in each.

| Core | Depth | Display memory | `Menu` | The menu's stack | RAM in all | Firmware |
|---|---|---|---|---|---|---|
| Cortex-M1, software | 4 bpp | 1,320 B | 104 B | 972 B | 2,396 B | 27,626 B |
| Cortex-M1, clut_dma | 4 bpp | 2,280 B + CLUTs 128 B | 112 B | 964 B | 3,484 B | 27,930 B |
| Cortex-M1, software | 8 bpp | 2,280 B | 104 B | 900 B | 3,284 B | 26,982 B |
| Cortex-M1, clut_dma | 8 bpp | 4,200 B + CLUTs 256 B | 112 B | 892 B | 5,460 B | 27,202 B |
| GoRV32, software | 4 bpp | 1,320 B | 104 B | 796 B | 2,220 B | 30,456 B |
| GoRV32, clut_dma | 4 bpp | 2,280 B + CLUTs 128 B | 112 B | 780 B | 3,300 B | 30,808 B |
| GoRV32, software | 8 bpp | 2,280 B | 104 B | 748 B | 3,132 B | 29,880 B |
| GoRV32, clut_dma | 8 bpp | 4,200 B + CLUTs 256 B | 112 B | 732 B | 5,300 B | 30,104 B |

- The display memory: a strip of 8 pixel rows, 960 bytes at 4 bpp, 1,920 at 8; with clut_dma two; and the transmit row, 360. With clut_dma also the theme's two CLUTs in use, light and dark, in the RAM clut_dma reads. In software the CLUTs are constants of the firmware.
- The GoRV32 at 8 bpp with clut_dma: of its 32 KiB of fbmem, 27.6 KiB are left for the stack.
- The GoRV32 again on clut-dma `ab1ad4e`, its On-Chip RAM 32 KiB and its fbmem 32 KiB: the times of the table above the same, to the tenth of a millisecond; the bytes on the wire at 2, 4 and 8 bpp with clut_dma the same as the PC's, 43 of 43 keys.

A bitmap of the whole screen at 2 bpp (the feature `full`) on the GoRV32, in its 32 KiB of fbmem, on clut-dma `ab1ad4e`: the screens after each key the same as with two tile rows, 43 of 43, in software and with clut_dma.

| Engine | Whole screen | Focus move | Display memory | `Menu` | The menu's stack | RAM in all | Firmware |
|---|---|---|---|---|---|---|---|
| software | 129.3 ms | 36.9 ms | 15,210 B | 104 B | 732 B | 16,046 B | 28,600 B |
| clut_dma | 71.5 ms | 21.2 ms | 15,210 B + cluts 256 B | 112 B | 668 B | 16,246 B | 28,536 B |

- The display memory: the bitmap of 30 tile rows, 14,400 bytes, its tile map, 450, and the transmit row, 360.
- With clut_dma the whole screen 12 ms slower than with two tile rows: the CPU draws the whole bitmap, then clut_dma sends it; with two tile rows the CPU draws while clut_dma sends.

### The memory

| Board | Display memory | `Menu` | The menu's stack | RAM in all | Firmware |
|---|---|---|---|---|---|
| STM32G0B1 | 1,215 B | 128 B | 848 B | 2,191 B | 35,972 B |
| AT32F405 | 1,215 B | 128 B | 780 B | 2,123 B | 35,544 B |
| PY32F030 | 1,215 B | 128 B | 888 B | 2,231 B | 35,896 B |
| ESP32-C3, at `d5e675d` | 1,215 B | – | 712 B | – | 134,528 B, the image |
| Tang Nano 20K, Cortex-M1, software | 1,350 B | 104 B | 920 B | 2,374 B | 26,070 B |
| Tang Nano 20K, Cortex-M1, clut_dma | 1,350 B + cluts 256 B | 112 B | 832 B | 2,550 B | 25,930 B |
| Tang Nano 20K, GoRV32, software, at `65a477e` | 1,350 B | 104 B | 732 B | 2,186 B | 28,568 B |
| Tang Nano 20K, GoRV32, clut_dma, at `65a477e` | 1,350 B + cluts 256 B | 112 B | 668 B | 2,386 B | 28,504 B |

- The display memory: what the application lends the menu, the bitmap and the tile map (495 bytes for one tile row, 990 for two) and the bus's buffers (two pixel rows, 720 bytes; on the Tang Nano one, 360). With clut_dma also the cluts, 256 bytes, in the RAM clut_dma reads. The demo's About form shows this figure as VRAM, in KB of 1024 bytes, rounded to a tenth: 1,215 bytes read 1.2 KB.
- `Menu`: the menu itself, the bus included. The crate has no statics of its own. The ESP32-C3 prints it at its start, before its USB console opens: not seen.
- The menu's stack: the most a call into the menu takes below the caller, over the demo's keys, with the feature `view`; the most of three runs.
- The firmware: the whole program in flash, on the ESP32-C3 its image. The Tang Nano has no flash: the code, its constants and the fonts, loaded into the RAM of the soft core. The GoRV32 holds the firmware in its 32 KiB of on-chip RAM, only read; the display memory, the data and the stack in the 32 KiB of fbmem, a block RAM beside it: a store to the on-chip RAM can change a bit of a word stored before it (`gorv32-ram-fault/`). English only.
- Of the firmware: the crate's code 11.4 to 11.7 KiB on the Cortex-M boards, 13.4 to 13.8 KiB on the GoRV32, 15.2 KiB on the ESP32-C3; the fonts 11.1 KiB for the demo in English and Chinese, 7.4 KiB in English only on the Tang Nano; the forms and their texts at most 2.7 KiB.

### An application: arm_can_tool

The menus of arm_can_tool, 34 forms in English and Chinese, on the AT32F405, at `5235a99`: a whole screen 37.7 ms, a focus move 9.3–9.4 ms. RAM: display memory 1,215 bytes, `Menu` 128, the menu's stack 964 over a walk through all its forms, 2,307 bytes in all. Firmware 54,028 bytes: the crate's code 12,266, the fonts 21,403 (99 Chinese characters), the forms and their texts at most 8,157.

### A picture: the oscilloscope

The oscilloscope example, 280 × 240 in landscape, RGB444. The table below: a whole screen sent, the keys `r` and `g` (the picture the whole height), the same time.

| Board | Depth | Whole screen | Bitmap, tile map | Stack, the menu's | Firmware | On the code of |
|---|---|---|---|---|---|---|
| AT32F405 | 8 bpp, strips of 8 rows | 37.6 ms | 2,240 B | 5,168 B, 984 B | 32,996 B | `5235a99` |
| AT32F405 | 4 bpp, strips of 8 rows | 37.5 ms | 1,120 B | 4,048 B, 1,000 B | 33,436 B | `5235a99` |
| AT32F405 | 2 bpp, one tile row | 42.9 ms | 560 B, 18 B | 3,944 B, 1,432 B | 32,692 B | `5235a99` |
| STM32G0B1 | 8 bpp, strips of 8 rows | 84.2 ms | 2,240 B | 5,900 B, 1,628 B | 33,132 B | `5235a99` |
| STM32G0B1 | 2 bpp, one tile row | 109.0 ms | 560 B, 18 B | 4,204 B, 1,604 B | 33,064 B | `5235a99` |

- The AT32F405: the wire is the limit, 29.9 ms at 27 MHz, at most about 33 frames a second. At `f700f2b`, the whole screen sent each frame: at 8 and 4 bpp the depth made no difference, nor the strip, from 2 rows to the whole screen, 25 to 28 frames a second; at 2 bpp, at `fde1671`, 22 to 23. A bitmap of the whole screen gave 1 frame a second more, for 30 times the RAM.
- The STM32G0B1, a Cortex-M0+ at 64 MHz: the processor is the limit, the trace and the expansion of the colours; the wire is 25.2 ms at 32 MHz. 2 bpp is 24.8 ms slower than 8 bpp.
- The AT32F405 is driven by touch while running: a focus move 5 to 25 ms, a step of the position with the picture sent again about 42 ms.

Only the rows of the trace sent, those of the trace shown and of the new one: frames a second, running, by V/div. The trace spans 165, 87 and 39 of the 240 rows.

| Board | Depth | 1V | 2V | 5V | On the code of |
|---|---|---|---|---|---|
| AT32F405 | 8 bpp, strips of 8 rows | 29 | 50 | 89 | `5235a99` |
| AT32F405 | 4 bpp, strips of 8 rows | 29 | 50 | 89 | `5235a99` |
| AT32F405 | 2 bpp, one tile row | 25 | 41 | 72 | `5235a99` |
| STM32G0B1 | 8 bpp, strips of 8 rows | 13 | 19 | 27 | `5235a99` |
| STM32G0B1 | 4 bpp, strips of 8 rows | 14 | 20 | 27 | `5235a99` |
| STM32G0B1 | 2 bpp, one tile row | 10 | 16 | 23 | `5235a99` |

- The AT32F405, the wire the limit: the frames a second nearly in proportion to the rows sent, at 5V more than three times the whole screen's.
- The STM32G0B1, the processor the limit: the trace computed and drawn in every strip it meets; at 5V about twice the whole screen's.

![The oscilloscope in its round layout: T/div and V/div above the trace, Run and the fps below, stopped, running, stopped](docs/oscilloscope-round.gif)

On the Sunton, the ESP32-C3 at 160 MHz with its round GC9A01, 240 × 240, RGB444, SPI at 40 MHz by DMA: the round layout of `scope.rs` (its feature `round`), T/div and V/div above the graph, Run and the fps below, the graph the rows 64 to 175 across the whole width. The trace spans 111, 59 and 27 of the graph's 112 rows.

| Depth | Whole screen | Whole picture | 1V | 2V | 5V | Stack, the menu's | Image | On the code of |
|---|---|---|---|---|---|---|---|---|
| 8 bpp, strips of 8 rows | 35.4–35.9 ms | 20.7–21.1 ms | 48–49 | 68 | 92 | 5,008 B, 944 B | 139,184 B | `d5e675d` |
| 4 bpp, strips of 8 rows | 35.3–35.8 ms | 20.4–20.8 ms | 50 | 70 | 94 | 4,048 B, 944 B | 139,472 B | `d5e675d` |
| 2 bpp, one tile row | 36.4–36.6 ms | 21.7–22.1 ms | 45 | 64 | 87–88 | 4,008 B, 1,368 B | 138,192 B | `d5e675d` |

- The processor is the limit: the wire is 17.3 ms for a whole screen, 8.1 ms for the graph's 112 rows. 4 bpp is a little faster than 8, 2 bpp a little slower.
- Not one for one with the boards above: a graph of 112 rows, not 240.
- The DMA bus drives CS by the SPI, low for each transfer. With CS held low for good, the panel froze once while running, until a reset: a clock edge slipped, and no CS edge to find the bytes' boundary again.

### What the measurements say

| Finding | Measured | On the code of |
|---|---|---|
| The wire sets the floor. Choose the SPI clock and the pixel format first. | the tables above: the AT32F405 32.7 ms for a wire of 29.9 | `5235a99` |
| RGB444 over RGB565: a quarter fewer bytes. | a whole screen, DMA: the STM32G0 41.9 ms in RGB444, 64.2 in RGB565; the ESP32-C3 30.7 and 35.9 | `fe05110`, `8be5f76` |
| DMA with two buffers: drawing and sending overlap only with two. | the PY32F030, a whole screen: blocking 156.4 ms, DMA with one buffer 126.4, with two 97.8; the second buffer 360 bytes of RAM | `d417694` |
| At opt-level `"z"` a HAL's byte loop can make a blocking bus 4 times DMA. | the STM32G0, a whole screen: blocking 178.0 ms, the SPI alone 138.1 for a wire of 21.6; DMA 41.9 | `d417694`, `fe05110` |
| Optimizing for speed pays on a slow core; on a fast one the wire is the time. | a whole screen, size against speed, and the firmware's growth: the STM32G0 41.9 against 31.2 ms, 11.6 KiB; the PY32F030 97.8 against 69.2 ms, 18.4 KiB; the ESP32-C3 30.7 against 21.6 ms, 24.0 KiB; the AT32F405 32.7 against 31.7 ms, 19.1 KiB | `fe05110`, `d417694`, `8be5f76` |
| Optimizing for speed: the whole firmware at opt-level 3, not the crate alone: the menu's generic code compiles in the application's crate. | – | – |
| clut_dma saves the CPU too: within 4 ms of the wire. | the tables above: 2.5 times software on the Cortex-M1, 2.3 times on the GoRV32 | `5235a99`, `65a477e` |
| clut_dma at 4 and 8 bpp as at 2: within 3 ms of the wire. | the Tang Nano at 2, 4 and 8 bpp: 2.6 to 2.7 times software on the Cortex-M1, 2.1 times on the GoRV32 | `0e84e72`, clut-dma `567cd42` |
| clut_dma with two tile rows in ping-pong, not a bitmap of the whole screen: the CPU draws the next tile row while clut_dma sends. | the Cortex-M1: two tile rows 29.2 ms, the whole screen 37.1; the GoRV32: 59.7 and 71.5 | `5f048d9`; the GoRV32 clut-dma `ab1ad4e` |
| On the GoRV32 optimized for speed, software gains a fifth, clut_dma a millisecond: its time is the wire. | a whole screen, size against speed: software 134.5 against 108.9 ms, clut_dma 59.7 against 58.7; the firmware 6.5 and 6.6 KiB more; the menu's stack 732 against 592 bytes, 668 against 528 | `65a477e` |
| In Embassy, the menu in a task of its own. | the STM32G0: a 1 ms task at higher priority within 13 µs of its time; in the same executor as the menu, 42 ms late | `fe05110` |

## Getting started

- **A user interface on the PC:** copy `template/`, set the two paths in its `Cargo.toml`, and run `cargo run -- n s v`. [SKILL.md](SKILL.md) goes through it step by step, and is written so an agent can design the menu for you; [STYLE.md](STYLE.md) is the style guide it applies: the structure of the menu, which field to use, the words, confirmations, languages.
- **On a board:** `boards/stm32g0`, the Nucleo-G0B1RE (embassy-stm32): the representative target, a small Cortex-M0+ as the crate is meant for. `boards/esp32` (esp-hal) is the convenient first board: no probe needed, flashed over USB, but with RAM to spare. Both have a blocking, a DMA and an Embassy variant. The STM32G0 board also drives an ILI9341 (`--features ili9341`) and the ST7789 in RGB565 (`--features rgb565`), draws the menu at 8 or 4 bpp (`bpp8`, `bpp4`), and runs the oscilloscope example in place of the demo (`picture`). Also `boards/at32f405` (registers only, touch; the demo menu, or with `--features template` the template; `bpp8`, `bpp4` the menu at 8 or 4 bpp; `picture` the oscilloscope, as on the STM32G0), `boards/arm-can-tool` (the menus of a debugger, on the same board), `boards/py32f030` (8 KiB RAM, touch, a serial console) and `boards/esp32c3`, the Sunton ESP32-2424S012 with its round GC9A01 (esp-hal, touch, the console on the board's USB).
- **The display:** an ST7789, ILI9341 or GC9A01, on any `embedded-hal` SPI device and DC pin, or a DMA bus of your HAL (the `Bus` trait). `Display::new(bus, panel, Rgb444)`, then `init(sequence)`, `clear()`, `on()`.

[INTENT.md](INTENT.md) says what the crate is for, [DESIGN.md](DESIGN.md) how it is made, and [AGENTS.md](AGENTS.md) how to work on it.

## Status

Not published. It is tested against the C reference frames of mui_2bpp (the forms of its `mui_test`) and the demo menu against its own frames, on the PC; the demo menu also on the STM32G0, ESP32 and ESP32-C3 (GC9A01) boards; the ILI9341 checked by eye; the AT32F405 and PY32F030 boards run the demo on a taller screen, checked by eye. The demo at 8 and 4 bpp is checked on the STM32G0, the ESP32-C3 and the AT32F405 against its own frames. The oscilloscope runs on the STM32G0 and the AT32F405 at 2, 4 and 8 bpp, on the AT32F405 by touch, and in its round layout on the ESP32-C3; its frames are tested on the PC. The demo menu keeps mui_2bpp's layout (a 16-pixel status row, 20-pixel icons); a new user interface takes the layout above.

## Licence

MIT-0 (MIT No Attribution). The fonts are under the SIL Open Font License 1.1 (Noto Sans CJK) and the Apache License 2.0 (Material Symbols); see `fonts/`.
