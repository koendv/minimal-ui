---
name: minimal-ui-forms
description: Write a user interface (menu) with the Rust crate minimal-ui - the state and its ids, the forms, check(), the fonts by the build step, the preview on the PC as braille. Use when asked to design, change or add a menu, form, screen, setting, button, checkbox, option, bar, list or status icon for minimal-ui.
---

# Writing a user interface with minimal-ui

minimal-ui draws menus with anti-aliased text on a colour display, in a few kilobytes of RAM: today the panels of the ST7789, the ILI9341 and the GC9A01, 240 pixels wide and 240, 280 or 320 high; the size and the zones are a `Screen` constant of the application, so another controller changes the screen, not the way forms are written. A user interface is a constant: forms of items, in flash. The values come from the application's state, through the trait `App`.

You write one file, `forms.rs`: the state, its ids, the forms. You look at the result on the PC, as braille in the terminal. No hardware is needed.

This file says how to write a user interface that builds; `<minimal-ui>/STYLE.md` says how to make it a good one: the structure of the menu, which item to take, the words, confirmations, languages. Read it before you design the forms, and run its checklist before you hand them over.

## 0. Ask for the panel

Before you design, ask the user, and do not guess:

- the size of the panel: 240 x 240, 240 x 280 or 240 x 320 (the ST7789's; the ILI9341 240 x 320); a GC9A01: assume 240 x 240, round, and ask the user to confirm;
- its corners: rectangular, or rounded, and then their radius in pixels; a round GC9A01: a radius of 120, the glass a circle;
- the keys: three, four or five, a rotary encoder, or touch (`EDIT`, STYLE.md §7, rule 1).

Other panels may be rectangular or have other corners. If the user does not know the radius, measure it on the board, with a test pattern written for the purpose (the crate has none): straight to the display, past the menu (`menu.display()`, `window()`, then the pixels row by row through the bus), draw in each corner quarter circles of radius 8, 16, … 64, centred on the corner's inside, each in its own colour (red, orange, yellow, green, cyan, blue, magenta, white), the rest black. An arc whose radius is at least the panel's shows whole; a smaller one is cut on the diagonal, where the rounded corner hides it. The smallest arc unbroken in its middle gives the radius; then again in steps of 2 from there. Then `Event::Refresh` brings the menu back. (The at32f405-app's 240 x 280 panel: 45 pixels.)

From the radius R, the span of each zone: x from i to 239 − i. e = min(y0, H − 1 − y1): the pixel rows between the zone and the nearer edge of the glass, y0 and y1 the zone's first and last pixel rows on the glass, H the glass's height. i, in steps of a tile, integers only:

```
i = 8
while i < R and e < R and (R − i)² + (R − e)² > R²:
    i = i + 8
```

(the zone's corner point, x i and y e, inside the corner's circle). Nothing of a zone outside its span: the corner hides it. c is the span of the status row and the back row. A radius of 45: c 48, x 48 to 191; the title (e 24) and the content rows from 8. A rectangular panel: 8 for every zone, c 8.

A GC9A01 (R 120): the screen is the whole glass, `Panel::new(&GC9A01, 240, 240, 0, 0, Orientation::Normal)`, `Screen { width_px: 240, height_px: 240, status_tile_rows: 4, title_tile_rows: 4, back_tile_rows: 5 }`. The zones keep off the glass's edge: the upper 8 rows of the status zone and Back's text ends 16 rows above the glass's edge, in the zone's colour. The icons and Back are centred: at the edge the circle leaves no room for a row from the left (the layout grid, below).

## 1. Start from the template

```sh
cp -r <minimal-ui>/template my-ui
cd my-ui
```

- In `Cargo.toml`, set the two paths to the subdirectories of the minimal-ui repository: `<minimal-ui>/minimal-ui` (with its feature `sim`, the preview) and `<minimal-ui>/tools/minimal-ui-fonts`.
- Build and look: `cargo run -- v`.
- The first build downloads two fonts, pinned, into `~/.cache/minimal-ui`; it needs the network once.

The template's files:
- `src/forms.rs`: the user interface; change it to yours.
- `src/main.rs`: the preview, and `check()` at compile time; leave it, but for `SCREEN`, the panel's size and zones.
- `build.rs`: makes the fonts from the texts in `src/forms.rs`; change `runtime_chars` only.
- `.cargo/config.toml`: a theme of the user interface's own, commented out; only when asked for other colours (STYLE.md §9.2): copy `minimal-ui/themes/default.toml`, change the colours, make the `.rs` with `tools/minimal-ui-theme`, and name it there.

## 2. The state and its ids

Each kind of value has its own id type, an enum of yours. A kind your forms do not use gets an empty enum (`enum None_ {}`).

| associated type | used by | method you write |
|---|---|---|
| `Page` | `Form { id }`, `Action::Goto`, `Choose { page }` | none (derive `Clone, Copy, PartialEq`) |
| `Flag` | `Check` | `fn flag(&mut self, id) -> &mut bool` |
| `Num` | `Number`, `Bar`, `Char` | `fn num(&mut self, id) -> &mut u8` |
| `Sel` | `Option`, `Radio`, `Choose`, `Rows::Choice` | `fn sel(&mut self, id) -> &mut u8` (the index of the choice) |
| `Txt` | `Text` | `fn text(&mut self, id, out: &mut dyn core::fmt::Write)` |
| `Level` | `Icon` | `fn level(&mut self, id) -> u8` (the index of the icon) |
| `List` | `ListLine`, `ListChoose`, `Rows::List` | `list_len`, `list_text`, `list_sel` |
| `Exit` | `Action::Exit(code)` | none: an enum of the codes, e.g. `enum Exit { Start }` (derive `Clone, Copy`); `()` if there is no exit button |

`flag`, `num`, `sel` and `list_sel` return the same place for an id at each call, a field of your state: the menu redraws the fields of a changed value by that place. A value kept in two places, or one your application changes itself, needs `Event::Refresh`. So does a list whose entries change: send `Event::Refresh` at once, before the next key or tap. The menu fits an open picker to the list and never chooses a row that is gone, but a tap before the Refresh lands on what the screen still shows.

Also `const EDIT: Edit`:
- `Edit::UpDown`: for next/prev/select keys or a rotary encoder; select enters an edit mode, where next and prev change the value.
- `Edit::Select`: for four or five keys, and for a touch panel alone; select changes the value; up and down change it too.

Two hooks, optional, for forms that do something:
- `fn enter(&mut self, page: Page)`: a form is entered, before it is drawn. Do an action there (save the settings), or fill the values the form shows (read the clock).
- `fn changed(&mut self, field: Field<Self>)`: the menu changed a value (`Field::Flag(id)`, `Num`, `Sel`, `List`), each step. Apply it there (a new speed, a brightness).

The traps:
- **Every method of a kind you use must be written.** The defaults panic (`unreachable!`). A `Check` without `flag()` builds, then panics in the preview.
- All id enums derive `Clone, Copy`; `Page` also `PartialEq`.
- Every form id appears once in `forms`; a second one panics when the menu starts.

## 3. The forms

```rust
const UI: Ui<State> = Ui {
    forms: &[Form { id: Page::Main, items: &[ /* items */ ] }, /* … */],
    font: Font(&fonts::TEXT),
    icons: Font(&fonts::ICON_FONT),
    status: STATUS, // the icons above every form, or &[]
    line_tile_rows: 4, // the height of a line in tile rows: 32 pixels
};
```

- The first form is the start, and where `home` goes.
- Coordinates are pixels. `y` is the baseline of the text.
- The colours are given in tiles of 8 x 8 pixels, so the layout is on a grid of 8: x a multiple of 8, a row 32 pixels high (4 tile rows, `line_tile_rows`), each item on the rows of the grid: a `y` between them stops the build ("an item takes more tile rows than Ui::line_tile_rows"). A field colours its own tiles (the focus, the edit), and a label must stay out of them: see STYLE.md, §2 rule 9.
- The cursor goes through the fields of a form in the order of `items`.
- One item a line, as a table: keep the forms out of `cargo fmt`, which would split every item over a line per field. The template's `main.rs` takes `forms.rs` by `include!("forms.rs")`, which `cargo fmt` does not follow: keep it so. As a module, write `#[rustfmt::skip] mod forms;`; a form elsewhere, `#[rustfmt::skip]` on its constant.

### The layout grid

The screen has zones, each with its own colours: the status row and the back zone 24 pixels (3 tile rows), their icons and text centred; the title and the content rows 32 (4 tile rows). Keep to this grid; it is the grid of the template, on 240 x 280, the panel of the boards:

| zone | pixel rows | what goes there | baseline y |
|---|---|---|---|
| status row | 0–23 | only the `status` items: icons (24 pixels, no text) | 24 |
| title | 24–55 | the title, a `Label` in capitals | 48 |
| content | 56–247 | six rows, 32 pixels apart | 80, 112, 144, 176, 208, 240 |
| (spare) | 248–255 | nothing: the top of Back's focus box | |
| back | 256–279 | the back or exit button, a `Width::Full` line whose x is the start of the corner span: x 8 on a rectangular panel, x 48 on corners of 45; or `Width::Min` at x 120, centred, on a user interface for panels of several corners, which fits them all. The text is drawn from x; the focus box always spans the whole row, 32 pixels high, the spare rows above included | 272 |

```rust
static SCREEN: Screen = Screen { width_px: 240, height_px: 280, status_tile_rows: 3, title_tile_rows: 4, back_tile_rows: 3 };
```

The icon font is 24 pixels for this status row: the build step's default (`Icons::Px24`). Other panels have the same zones, as many content rows as fit with 8 pixels left for Back's focus box, and the back zone at the bottom:

| screen | content rows | content baselines | back baseline |
|---|---|---|---|
| 240 x 240 (ST7789) | 4 (32 pixels spare) | 80 … 176 | 232 |
| 240 x 280 | 6 (8 spare) | 80 … 240 | 272 |
| 240 x 320 | 7 (16 spare) | 80 … 272 | 312 |

The back baseline is 8 pixels above the bottom: 24 below the top of its focus box, as every content row, so the text sits in its box as in theirs, and its descent stays on the screen. `height`, the content rows and the back baseline change with the panel; the rest stays, on a rectangular panel or one with rounded corners. A GC9A01 has its own table.

On a GC9A01, 240 x 240, round:

| zone | pixel rows | what goes there | baseline y |
|---|---|---|---|
| status row | 0–31 | the upper 8 empty; three icons, at x 80, 108, 136 (the icons, below) | 32 |
| title | 32–63 | the title at x 40 | 56 |
| content | 64–191 | four rows; labels from x 16, 8, 8, 24 | 88, 120, 152, 184 |
| (spare) | 192–199 | nothing | |
| back | 200–239 | Back centred, `Width::Min` at x 120; its text ends 16 rows above the glass's edge | 224 |

```rust
static SCREEN: Screen = Screen { width_px: 240, height_px: 240, status_tile_rows: 4, title_tile_rows: 4, back_tile_rows: 5 };
```

In a row whose labels start at x i, every field of the right column moves i − 8 to the left, its width unchanged: in row 1, `Check` at 192 and a `Number`'s right edge at 216; in row 4, 184 and 208. A full-width line in that row: `x: i`; in rows 1 and 4 the glass cuts the ends of its focus box, accepted.

mui_2bpp's layout, a reference: `Screen::MUI_2BPP`, a status row of 16 pixels (`status_tile_rows: 2`) with 20-pixel icons (`icons: Icons::Px20` in `build.rs`, baseline 18), title baseline 40, content rows from 72; only the crate's tests keep it, those against mui_2bpp's C frames among them (`tests/reference.rs`). Every user interface takes the grid above, the demo menu too (`minimal-ui-demo/demo/forms.rs`), and on rounded corners the corner span of step 0.

The columns below are for a width of 240; another width moves the right column, when a device needs it.

- Left column: labels at `x: 8`.
- Right column: the field of that row, e.g.:
  - `Check` at x 200;
  - `Option` at x 128, width 96;
  - `Bar` at x 152, width 74; with `value: true` (the number after the bar) at x 112, width 74, for up to two digits;
  - `Choose` at x 136: its option is written from x, left-aligned, so the longest option must end before x 232 (about 13 pixels a Latin letter, 24 a Chinese character);
  - two `Radio`s at x 128 and x 184;
  - `Number`: its right edge at x 224, as the option lines and checkboxes end there: numbers right-aligned, so the digits line up. A number is drawn from x, its field as wide as the digits of its maximum, so compute x from the font: `x: 224 - (TEXT.text_width("99") + 1) as u16` for a maximum of 10..99 (`"9"`, `"999"` for one or three digits), with `TEXT` the `Font` of the `Ui`.
- A full-width line (`Width::Full`) at `x: 8`: its text from x, its focus box across the screen, from edge to edge.
- A `Width::Min` button is centred on x: `x: 120` is the middle of the screen.
- More rows than the content zone has: use a scroll group (`Item::Scroll`, below), or a second form.

`check(&UI, &SCREEN)` runs at compile time. If an item breaks a rule, the build stops with a message, e.g.:
- `check: an item reaches into the status row`;
- `check: an item lies outside the screen`;
- `check: a form has no field the cursor can take`;
- `check: an item runs past the right edge` (a text, the number of a `Bar`, the longest option of a `Choose` or `Option`), or `past the left edge` (a centred button);
- `check: an item off the grid of tiles: x a multiple of 8 (a number, a centred button and an icon excepted)`;
- `check: an item reaches into the tiles of a field (its bar, and a tile at each side for the corners)`: a label too long for its row, in some language, or two fields too close; shorten the text or move the field (STYLE.md, §2 rule 9).

It also walks the paths through your forms, from the first one, as a user would with the buttons:
- `check: a Back with no form to go back to`: e.g. a Back button on the first form; nothing to go back to.
- `check: Back runs out of the forms it keeps: …`: Back keeps four forms; a Back past them goes to the first form, not to the form the user came from. Your forms go deeper than that, or buttons go round in a loop through forms with a Back (a "this form" button, two forms going to each other). Make the menu shallower or break the loop; or increase `STACK` in minimal-ui's `src/menu.rs`.
- `check: a loop with no way back to the first form`: somewhere the buttons lead only round in circles, or to a form with no button out. Give it a Back, or a button to the first form.
- `check: a form id used twice`, `check: a button or a choice goes to a form that does not exist`.

`check()` does not catch texts from the state, which are known only at run time, nor items overlapping in other ways (two labels on one row). Look at the preview. Nor values of the state out of range (a number below its min, a bar off its grid, a choice past its options): the preview names each field after the picture, `out of range at y 104`.

### The items

| item | what it is |
|---|---|
| `Label { x, y, text }` | text |
| `Text { x, y, label, id }` | read only: label, a space, the text of `text(id)` |
| `Icon { x, y, id, icons }` | the n-th character of `icons`, n = `level(id)` |
| `Button { x, y, text, action, width }` | `Action::Goto(page)`, `Action::Back`, `Action::Exit(code)`; width `Min` (a button, as wide as its text, centred on x) or `Full` (a line) |
| `Check { x, y, id, text }` | a checkbox, then text |
| `Radio { x, y, id, value, text }` | chosen: `sel(id)` becomes value |
| `Option { x, y, id, width, options }` | one of `options`, at the right of `width` pixels |
| `Number { x, y, id, min, max, format }` | `Format::Unsigned`, `Signed`, `Hex` |
| `Bar { x, y, id, min, max, step, width, scale, wrap, value }` | a bar for min..max (u8), a change of `step` a key; max on the grid min + k × step (`check()`); `width` pixels, or 0 for a pixel per step; `scale` 1, 2 or 4 multiplies that; `wrap: true` goes from max to min by a key or a tap; `value: true` writes the number after it |
| `Char { x, y, id }` | a character: space, A–Z, a–z, 0–9 |
| `Choose { x, y, id, options, page }` | the option chosen; select opens `page`, a choice screen |
| `Scroll { x, y, visible, rows }` | a scroll group: `visible` rows from y, 32 pixels apart |
| `ListLine`, `ListChoose` | the same, for a list from the state |

The rows of a scroll group (add `Rows` to the `use minimal_ui::{…}` line of `forms.rs`):
- `visible`: the rows shown at once, at most the content rows (6 on 240 x 280); fewer rows than `visible` is fine.
- `Rows::Items(&[...])`: any items; their `y` is not read; give `0`.
- `Rows::Choice { id, options }`: the options as radio rows. Select sets the choice and goes back.
- `Rows::List(id)`: a list from the state, the same.

A choice screen: the form `page` of a `Choose` holds a title and a scroll group of `Rows::Choice` with the same id and options:

```rust
Item::Choose { x: 128, y: 112, id: Sel::Mode, options: MODES, page: Page::Mode },
// …
Form { id: Page::Mode, items: &[
    Item::Label { x: 8, y: 48, text: "MODE" },
    Item::Scroll { x: 16, y: 80, visible: 6, rows: Rows::Choice { id: Sel::Mode, options: MODES } },
]},
```

A choice screen is left by choosing an option; it needs no Back button. Elsewhere, a way back is a button: `Action::Back` goes back one form, and again from there, up to four levels deep; there is no back key.

The cursor wraps: next on the last field goes to the first.

### Texts and fonts

- `build.rs` makes the text font from every string literal in `src/forms.rs`: only the characters used, any script Noto Sans CJK SC has (Latin, Chinese, Cyrillic, Greek, …). ASCII is always in.
- Texts written at run time by `text()` or `list_text()` that are beyond ASCII go in `runtime_chars` in `build.rs`.
- A character the font lacks stops the build with `not in the font`.
- One user interface per language: a `Ui` constant each, switched with `menu.set_ui(&UI_ZH)`. Forms in another file each go in `UiFont { forms }` of `build.rs`.

### Icons

- Icons are characters of the private use area of Material Symbols (outlined), written as `\u{…}` in a string.
- The icon font is made from the icons in your forms, 24 pixels high (the build step's default), for the status row of 24 pixels: Material Symbols at the optical size 24, drawn on the pixel grid.
- In `Ui.status`: `Item::Icon { x, y: 24, id, icons }`: the ink in pixel rows 2 to 21, centred. A space in `icons` is no icon.
- The places, in the corner span (step 0): from its end, 32 apart, x = 239 − c − 23 − 32 k, as long as x ≥ c. Rounded corners of 45 (c 48): 168, 136, 104, 72; a rectangular panel (c 8): 208, 176, … 16. Each icon (24 pixels, three tiles) has tiles of its own and a free tile before the next, so that one can be coloured or flashed alone. `check()` stops the build on two icons that share a tile. A GC9A01: `y: 32`, three icons at 80, 108 and 136, the battery on the right. The corner span at the top, 80 to 159, holds three icons only 4 pixels apart; a tile edge in each gap keeps each icon's tiles its own. More icons than places, or one user interface for panels of several corners: 4 pixels apart (28 a step) in the span of corners of 45, which fits every panel, a tile edge in each gap; the demo menu's five: 48, 76 and 112, 140, 168, a free tile between the two groups.
- As Android: system state from the right, the battery at the far right (the first place: 168, or 208), then signal and Wi-Fi; the device's own events (a warning, Bluetooth) from the left, the last places.

Some codepoints:

| icon | codepoint |
|---|---|
| battery 0 bar … 6 bar, full, charging | `ebdc f09c f09d f09e f09f f0a0 f0a1 e1a5 e1a3` |
| signal cellular 1 bar, 2 bar, full | `ebdf ebe3 e202` |
| wifi 1 bar, 2 bar, 3 bar, full | `ebe4 ebd6 ebe1 e63e` |
| bluetooth | `e1a7` |
| warning | `f083` |

All names and codepoints: `<minimal-ui>/fonts/MaterialSymbolsOutlined.codepoints`, a line per icon: name, hex codepoint (`grep battery <minimal-ui>/fonts/MaterialSymbolsOutlined.codepoints`).

## 4. Look at it

```sh
cargo run -- n n s v
```

The preview is the boards' console on the PC: keys, a character each, applied left to right; spaces and other characters are ignored, so `n n s v` is `nnsv`:

| key | |
|---|---|
| `n`, `p` | the cursor to the next or previous field; in an edit mode, the value |
| `s` | select: press the field: a button acts, a checkbox toggles, a field enters or leaves its edit mode |
| `u`, `d` | change the value (with `Edit::Select`) |
| `h` | home: the first form |
| `r` | refresh: the whole screen drawn again |
| `t` | the theme: dark, then light again |
| `v` | view: the screen as a black and white bitmap, in braille (below) |
| `i` | image: the screen as a PNM picture (P3, 4 bits per colour); `MINIMAL_UI_PNM=dir` writes it to a file |

**`v` is a bitmap, not text.** Each braille character is a cell of 2 x 4 pixels: its 8 dots are the 8 bits of U+2800..U+28FF, a dot where the pixel is ink (Unicode's dot order: bit 0 1 2 6 down the left column, 3 4 5 7 down the right). A line is a row of cells, 4 pixel rows; blank cells at its end are left out, and a row of blank cells is an empty line; a screen is height / 4 lines (70 on 240 x 280). Do not read the characters as text: decode them, and look at the picture or read it by OCR:

```sh
cargo run -- n s v | <minimal-ui>/tools/braille2pbm.py --height 280 --scale 3 -o screen.pbm
```

`--height` is the screen's: 280 for the template, 240 on a GC9A01.

(`--all` for every `v` of the line; lines of other text, a board's `done …`, are skipped.)

In the braille the focus and the `Min` buttons are inverted: solid dots with the text cut out (for OCR: white text on black). A `Full` button is a plain line until it has the focus.

Braille has no colour and no grey: a field in its edit mode looks the same as with the focus only (the edit colour differs), and anti-aliased edges are ink. To check an edit mode, or any colour, use `i`: the PNM is the screen as the display shows it; `t` first for the dark theme.

An exit button ends the keys: the preview writes `-- exit --` and ignores the rest.

The loop is: edit `forms.rs`, `cargo run -- … v`, read, change. Check every form you were asked for, and the focus on each field; then the checklist of STYLE.md.

## 5. On the board

- The same `forms.rs` goes into the firmware.
- The application gives the menu its display and the memory, then calls `menu.update(event, &mut state)` for each key.
- The display goes on a bus. A DMA bus is preferred, even with one buffer: on the PY32F030 at opt-level `"z"` a whole screen takes 126 ms, against 156 ms blocking, in the same RAM. Two buffers in ping-pong: 98 ms, for 360 bytes more; the menu draws the next pixel row while the DMA sends the row before. The bus is the board's, on the trait `Bus`; the model is the `dma_bus.rs` of the nearest board: `boards/stm32g0` (embassy-stm32, DMA1 by its registers), `boards/py32f030` (py32f0xx-hal), `boards/at32f405` (registers only), `boards/esp32` and `boards/esp32c3` (esp-hal).
- The crate's `SpiBus`, on any `embedded-hal` SPI device and DC pin, needs no DMA: for bringing up a panel.
- The pixel format: `Rgb444` is preferred where the controller and the panel take it (the ST7789, the GC9A01; the ILI9341 takes only `Rgb565`). RGB444 sends a quarter fewer bytes, 3 for 2 pixels against 4: on the STM32G0 at opt-level `"z"` a whole screen takes 42 ms in RGB444, against 64 ms in RGB565, and the two DMA buffers 720 bytes against 960. The menu's colours are the themes' cluts, in either format.
- The console of the boards: the board reads a key, a character, from its UART, and turns it into an event for `menu.update()`, as the preview does; `v` and `i` call `menu.print(Print::Braille, …)` and `menu.print(Print::Pnm, …)`, with the crate's features `view` and `image` (without them no printing code in the firmware). See the key loop of `boards/stm32g0/src/main.rs`.
- The release profile: `opt-level = "z"`, for size; the menu then takes some 43 ms for a whole screen and 14 ms for a focus move on a 64 MHz Cortex-M0+. For speed (INTENT.md's limits: over 100 ms), `opt-level = 3` for the whole firmware: there 31 ms and 9 to 10 ms, a quarter less time, a third more flash (12 KiB); with a blocking bus 68 ms instead of 178. Where speed pays: OVERVIEW.md, What the measurements say.
- A touch panel: the forms stay as they are; touch works the same with either edit mode, and a touch panel alone takes `Edit::Select`. The workspace crates `cst816t` (the touch controller, on embedded-hal) and `touch-nav` (its samples as navigation, a step every 24 pixels from touch-down) turn touches into the menu's events, as five keys: a tap selects the focused field (`Event::Select`; with `Edit::Select` a value steps up, with `Edit::UpDown` it enters or leaves its edit mode); a drag up or down moves the focus (`Event::Move`, held at the first and last field); a drag left or right steps the focused value (`Event::Step`: right is more, held at its ends, faster when the drag is fast: x2, x5); a swipe from the left edge goes back (`Event::Back`), as on Apple Watch and Wear OS. Nothing is aimed at, so the rows need not be finger-sized. `boards/at32f405`, `boards/arm-can-tool` and `boards/py32f030` show it, with the panel's size and measured margins in their `NAV` constant.

See `boards/stm32g0` (the Nucleo-G0B1RE, the representative target) and `boards/esp32` (the convenient first board) in the repository, and their Embassy examples in `src/bin/embassy.rs`; `boards/at32f405`, `boards/arm-can-tool` and `boards/py32f030` for a touch panel.
