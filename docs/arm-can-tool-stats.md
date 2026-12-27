# arm_can_tool on minimal-ui: statistics

![arm_can_tool's menus on minimal-ui, 240 × 280, in English and Chinese](arm-can-tool-menu.gif)

## Hardware

| | |
|---|---|
| MCU | AT32F405, Cortex-M4F, 216 MHz, 256 KiB flash, 96 KiB RAM |
| display | ST7789, 240 × 280 pixels, rounded corners; SPI at 27 MHz, with DMA |
| touch | CST816T touch sensor, I2C |

## User interface

| gesture | action |
|---|---|
| drag down / up | next / previous field; leaves edit mode |
| drag right / left | increase / decrease the value of the field with the focus, in or out of edit mode |
| tap | act on the field: a button opens its form, a checkbox toggles, a value field enters or leaves edit mode |
| swipe from the left edge to the right | back to the previous form |

A step every 24 pixels of drag; a faster drag steps a value by 2 or 5 instead of 1.

## Content

| | |
|---|---|
| screens (forms) | 17 per language, 2 languages (English, Chinese): 34 |
| items | 129 per language: 56 labels, 32 buttons, 20 checkboxes, 8 options, 8 numbers, 2 texts, 2 scroll groups, 1 bar |
| font | Noto Sans CJK SC, 24 pixels, anti-aliased: 2 bits per pixel, 4 levels |
| Chinese characters | 99 distinct |
| glyphs in the text font | 208: 99 Chinese, 95 ASCII, 6 Cyrillic, 5 Japanese, 3 Korean |

## Times

| | ms |
|---|---|
| full screen update | 37.7 |
| into a form | 32.3–39.0 |
| focus switch | 7.7–10.0 |
| focus switch over labels | 11.4–28.3 |
| focus switch that scrolls a scroll group | 37.7–38.9 |

Measured over a walk through all forms, twice (feature bench, the walk in docs/measuring.md), on the code of `5235a99`, optimized for size: opt-level `"z"`, the default. Each key sorted by what it changes on the screen, the same walk in the simulator: a select that changes the title goes into a form; a next that changes more than the rows of the two focus boxes scrolls; a next that changes the two focus boxes apart switches over labels, the rows between them sent too. At 216 MHz the SPI is the time: 29.9 ms for a whole screen at 27 MHz.

## RAM (96 KiB)

On the code of `5235a99`, the walk three times.

| | bytes |
|---|---|
| static RAM (.data + .bss) | 4 |
| display memory: bitmap 480 + tile map 15 + DMA buffers 720 | 1,215 |
| `Menu`, the bus included | 128 |
| max stack, measured over a walk through all forms, display memory and state included | 3,788 |
| of which the menu's stack | 964 |

All RAM in use is stack: about 3.7 KiB of 96 KiB.

## Flash (256 KiB)

On the code of `5235a99`.

| | bytes |
|---|---|
| code | 23,952 |
| fonts, anti-aliased, 2 bpp: text 20,769 + controls 626 + icons 8 | 21,403 |
| other constants: forms, strings, tables | 8,673 |
| total | 54,028 (53 KiB) |

The fonts are two fifths of the flash: each Chinese character costs about 143 bytes, 138 of glyph data and 5 of index. Of the text font, the 99 Chinese characters take 14,150 bytes, the 95 ASCII characters 5,357.
