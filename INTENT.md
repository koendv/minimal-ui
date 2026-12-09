# minimal-ui: intent

What the crate is for, and what it is not. DESIGN.md says how it is made.

## The aim

A menu library that does anti-aliasing, using the clut-dma memory design: 2 bpp bitmap, tile map, clut.
Slanted towards compile time heavy, store-precalculated-in-flash, small ram, light at runtime.

Drawing the menu is mainly just drawing text: the anti-aliasing comes from the fonts.

The user ought to be able to design a user interface using an agent, not really knowing the details of the crate.

Three limits, the yardstick for later decisions:

- Flash only for what stays small: the cluts and the checks of the forms, yes; whole pre-rendered forms or a tile map per form, no: flash would fill quickly.
- At run time stay light by sending less (partial updates, only the tile rows that changed), not by calculating faster.
- Below 100 ms an operation looks instantaneous to a person. Over 100 ms: optimize for speed. Under 50 ms: optimize for size. In between: a judgment call, by how often the operation happens. Measured on the board of the application.

A 16-bit frame buffer for a 240×240 display takes 115,200 bytes.
The clut-dma demo (`clut-dma/esp32/`) draws the same menus with 3,218 bytes for one tile row, 5,138 for two, 15,698 for the full screen.
The saving comes from the format: a 2 bpp bitmap, a tile map and a clut.
This crate makes that format usable without the hardware of clut-dma, on any MCU with an SPI.

## For whom

Someone who builds a device with a microcontroller and a small display, in Rust, and wants a menu: settings, values, choices.
Not a graphics programmer: they write forms, not drawing code.

## For which MCU

Where a frame buffer does not fit, or not beside the application:

| | | why |
|---|---|---|
| RAM | 8–64 KiB | 112.5 KiB for a 16-bit frame buffer is impossible; under 3 KiB for the menu with one tile row fits |
| Flash | 128–512 KiB | some 20–30 KiB for the menu and a slimmed font (the C of the clut-dma demo: 9.6 KiB mui and u8g2, 11.6 KiB fonts), plus the application |
| SPI | 20 MHz or more, DMA if possible | the SPI determines the time |
| Rust | a HAL for `embedded-hal` | STM32, RP2040/RP2350, nRF, ESP32-C, CH32V, SAMD |

For instance STM32G0, STM32F103, STM32G4, CH32V203, SAMD21, nRF52832; or RP2040, ESP32-C3, ESP32-C6, where the RAM goes to the application, Wi-Fi or BLE instead of a frame buffer.
Below some 8 KiB of RAM it gets tight; a part with PSRAM, an ESP32-S3 for instance, can take LVGL instead.

The first target, the classic ESP32 of the clut-dma demo, is not the sweet spot (520 KiB RAM, a fork of the compiler); it is first because the board checks exist.
A second target shows the point: an STM32G0 (a Nucleo-G0B1RE), with stable Rust and a buffer of one tile row.
First measured there, on the code of `fd747f8` (the current figures: OVERVIEW.md): 1.9 KiB of display memory and a stack high-water of 3.8 KiB for the whole firmware, 0.9 KiB for the menu; about 31 KiB of flash for the crate, its fonts and the forms (crate code 15.7 KiB, fonts 11.7 KiB, forms and texts ≤ 3.4 KiB); 35 ms for a whole screen, 10 ms for a focus move, by DMA at 32 MHz, the crate at opt-level 3.

## What the application does

1. Chooses, at compile time: the driver, the buffer, the screen, the font.
2. Gives the crate an SPI and the pins of the display.
3. Writes the forms, as constants, and the fields: its own state, with a field for each value the forms show.
4. Calls the crate with an event (next, prev, select, home, up, down, refresh, status) and its state; the crate applies the event and draws.

## What the crate does

The rest: the forms, the fields, the drawing, the colours, the SPI.
It owns no task and no executor: it runs when the application calls it.

## What it is

- On the model of mui: forms, fields, focus, edit modes; all that mui_2bpp does, in a new design.
- 2 bpp, always anti-aliased.
- Two themes, light and dark, switchable at run time; the colours from a theme file, which the application can replace.
- A buffer of one tile row, two tile rows, or the full screen, as u8g2, set at compile time.
- One text font, Noto Sans CJK SC at 24 pixels by default or any font the application gives, slimmed to the characters of the forms, set at compile time.
- Forms as constants: the field ids checked by the compiler.
- Remote support: a print of the screen on the console, as braille or as a PNM bitmap, and a way to send events from the console prompt.
- `no_std`, standalone.

## What it is not

- Not a graphics library: no drawing calls for the application, no fields of its own.
- Not 1 bpp; no switching of anti-aliasing.
- Not a model of the hardware of clut-dma: no registers. A pass goes to the display as a request in the form of clut_dma's registers, and the crate's engine expands the request in software (DESIGN.md, Interface); the registers of an engine in hardware stay the board's.
- Not a replacement for LVGL: menus only.
- Not a wrapper of the C code, and not a line-by-line port: Rust, with as much as possible at compile time.
