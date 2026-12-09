# arm_can_tool's menu: u8g2 and minimal-ui

A comparison of two libraries, u8g2 with mui, and minimal-ui, drawing the same menu on the same processor.
The menu is the settings menu of [arm_can_tool](https://github.com/koendv/arm_can_tool): 34 pages, 17 English, 17 Chinese, 129 fields per language.

## Measurements

| | **u8g2 + mui** (SH1107 OLED) | **minimal-ui** (ST7789 LCD) |
|---|---|---|
| Screen | 128 × 128, monochrome | 240 × 280, colour |
| Pixels | 16,384 | 67,200 (4.1 ×) |
| Font | Unifont 16 px, 1 bpp, 279 glyphs | Noto Sans CJK 24 px, 2 bpp, anti-aliased, 208 glyphs |
| RAM, static | 2.4 KiB | 1.4 KiB |
| RAM, stack | 0.7 KiB | 1.0 KiB |
| Flash: menu without fonts | 23.6 KiB | 21.1 KiB |
| Flash: fonts | 7.6 KiB | 20.9 KiB |

Flash sizes from firmware map. u8g2 stack size: 0.7 KiB measured maximum. minimal-ui stack size is measured maximum stack size during run. minimal-ui measured on the code of `027ed79`, optimized for size: the menu without fonts is the crate's code (13.1 KiB) and the forms with their texts (8.0 KiB).

## Conclusions

- The menu changed from black and white with 16-pixel characters to colour with anti-aliased 24-pixel characters.
- The code changed from handwritten C to agent-generated rust.
- The flash for the menu, without fonts, decreased from 24 KiB to 21 KiB.
- The flash for the fonts increased from 8 KiB to 21 KiB.
- The RAM decreased from 3.2 KiB to 2.3 KiB.
