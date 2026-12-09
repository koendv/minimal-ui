# Flash inventory

Where the flash of a firmware with minimal-ui goes, per part and per function, and which library code the crate pulls in. The base for the optimizations of the crate: flash first, then speed.

Measured on the code of `027ed79`. The demo menu (`minimal-ui-demo/demo/forms.rs`), the default features, release builds, opt-level `"z"`, the default of every board. The method: `nm -S -C` per symbol, `objdump -d -C` for the callers (docs/measuring.md, The flash). The parts, the functions and the library code: the PY32F030, the board with the least flash (64 KiB).

## The firmwares

| firmware | bytes |
|---|---|
| STM32G0 (Nucleo-G0B1RE), DMA bus | 36,384 |
| STM32G0, Embassy | 39,044 |
| AT32F405 | 35,984 |
| PY32F030 | 36,408 |
| arm_can_tool (AT32F405) | 54,452 |
| Tang Nano 20K, Cortex-M1, English, clut_dma | 26,542 |
| Tang Nano 20K, GoRV32, English, clut_dma | 29,080 |

The text of `arm-none-eabi-size`. The Tang Nano 20K has no flash: the debugger loads the code, its constants and the fonts (6,970 bytes, English) into the RAM of the soft core; the sum of these sections.

## Per part, PY32F030, in bytes

| part | bytes |
|---|---|
| minimal-ui code, with its generics | 12,962 |
| fonts: text 9,466 (both languages), icons 1,321, controls 626 | 11,413 |
| board, demo, run-time: the console, the start, the DMA bus | 4,566 |
| constants without a symbol: forms, texts, strings | 2,711 |
| touch: the I2C by GPIO 756, `touch-nav` 718, `cst816t` 402 | 1,876 |
| `compiler_builtins` (division, `memcpy`, `memset`) | 1,630 |
| `core` (fmt, panics, slices) | 730 |
| other named data: the cluts 256, the screen 8 | 264 |
| the vector table | 188 |
| `.text` between the symbols | 68 |
| total | 36,408 |

- The fonts are the largest part after the crate's code. The text font and the icons are slimmed to the characters of the forms already: the icons are the demo's 18 status icons.
- The crate's code: the symbols named `minimal_ui::` or `<minimal_ui::` (docs/measuring.md). What the board inlines counts with the board. The HAL (py32f0xx-hal) is inlined into the board: no symbol of its own.

## The largest functions

PY32F030.

| bytes | function | note |
|---|---|---|
| 2,960 | `Menu::update` | all events in one `match`, the touch events included |
| 2,424 | the board's `run` | the console loop and the touch |
| 2,096 | `draw_item` | every kind of item |
| 1,192 | the board's `main` | the start: clocks, SPI, DMA, the panel |
| 804 | `Menu::send` | the messages to the fields |
| 594 | `memcpy` | |
| 456 | `bar` | |
| 452 | `BitBangI2c` | the board's I2C by GPIO, for the touch chip |
| 436 | `layout::layout` | |
| 398 | `u32_div_rem` | |
| 376 | `TouchNav::notch` | |
| 352 | `Menu::notify` | |
| 328 | `core::fmt::write` | only by the vtable of `dyn Write` (below) |
| 276 | `check::extent` | only for the touch: the place of a tap, in `update` |
| 260, 224 | `Menu::prev_field`, `next_field` | |
| 256 | `Canvas::draw_glyph` | |
| 252 | `TouchNav::drag` | |
| 234 | `Cst816t` | reading the touch chip |

## The library code

PY32F030.

| library code | bytes | called by | what it means |
|---|---|---|---|
| `core::fmt::write`, `Pen::write_fmt`, `Pen::write_char` | 466 | nobody: the vtable of `&mut dyn core::fmt::Write` in `App::text()` and `list_text()` holds every method of the trait | gone only without `dyn`: the deferred "no dyn" |
| `memcpy` | 604 | the board's `run` (7), `draw_item`, `update`, `target`, `TouchNav::drag` | copies of large values; gone only when all callers go |
| `u32_div_rem` and its entries | 478 | `number()`, `draw_item`, `update` (2), `bar_value` (2), the board's `run`, its clock and its delay | needed |
| `memset`, `memclr` | 542 | clearing the bitmap and the map: `draw_item`, `update`, the board | needed |
| `memmove` | none | | |
| `u64_div_rem` | none | | the STM32G0's HAL pulls it in, for the PWM of its backlight: 904 bytes there |

The board's console does not use `core::fmt`: `say!` writes strings and numbers. Its `print!` and `println!` are not called.

## Candidates, ranked by flash

| # | candidate | estimated gain | API change |
|---|---|---|---|
| 1 | the touch events (`Tap`, `Step`, `Move`, `Back`) only with a feature, or the events as types | unknown, about 0.5 to 1.5 KiB of the crate's code; to be measured | a feature, or more |
| 2 | no `dyn Write` in `App::text()` and `list_text()` | 466 | yes: the deferred "no dyn" |
| 3 | no `memcpy` of large values | up to 0.6 KiB, only when the board's copies go too | none |
| 4 | the text font slimmed further | to be measured | none |

- Candidate 1 is measured first: a build in which `update` does not handle the touch events, against the present one. The touch of the board itself, 1,876 bytes, is the application's: it goes with a board without touch.
- The STM32G0's backlight by `SimplePwm`, a candidate before: the STM32G0's board only, not the crate; `u64_div_rem` and `SimplePwm::new`, about 1.2 KiB there.
