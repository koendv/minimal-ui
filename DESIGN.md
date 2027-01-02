# minimal-ui: design

A `no_std` Rust crate: menus on the model of mui_2bpp, at 2, 4 or 8 bpp, anti-aliased, on an SPI display, in a few kilobytes of RAM; beside the menu, a picture drawn by the application.
At 2 bpp it is the clut-dma format (2 bpp bitmap, tile map, clut) in software, at 4 and 8 bpp strips of indices through a CLUT (The depth); see `clut-dma/esp32/README.md` for the demo it comes from, and `clut-dma/mui_2bpp/` for the C it ports.

Why: INTENT.md; what it does and measures: OVERVIEW.md; the way here: PLAN.md.
The aim throughout: as much as possible at compile time and build time, as little as possible at run time.

## The crate

- Name `minimal-ui` (mui.h: "Monochrome minimal user interface").
- Licence MIT-0 (MIT No Attribution).
- A new design on the model of mui: forms, fields, focus, edit modes. It does all that mui_2bpp does, but it is not a line-by-line port: no fds string, fewer kinds of field, one scroll group, and as much as possible at compile time. No C inside.
- The frames of mui_2bpp are the reference of the tests of mui_test's forms. The demo menu, after mui_2bpp's but with forms of its own (Brightness on SETTINGS, the serial port's form SERIAL, ABOUT without the empty CPU row), has the crate's own frames, approved by eye.
- Flash: the forms as typed constants take some 16 bytes per item on a 32-bit MCU, plus the texts: for the demo menu about 800 bytes per language, against 409 bytes of fds in C (`fds_en`); C has a muif table besides, Rust has none. Negligible beside the font (9,466 bytes). The menu's flash in all, about 26 KiB on the STM32G0: OVERVIEW.md.
- Executor-free: no task, no executor, no queue; the application calls the crate.
- First target: an ESP32 with `esp-hal`, the board of the clut-dma demo.
- Second target: a Nucleo-G0B1RE (STM32G0B1RE), on the desk, with stable Rust and a buffer of one tile row.
  The ESP32 is Xtensa: Espressif's fork of the Rust compiler, installed with `espup` (`. ~/export-esp.sh` in each shell). RISC-V parts as the ESP32-C3 build with stable Rust.

## Compile time

Chosen at compile time, not at run time:

- Buffer: one tile row, two tile rows, or the full screen, as u8g2 (`_1`, `_2`, `_f`); any number of tile rows from one to all works.
  One code path: the buffer is a number of tile rows, and a screen is drawn in passes of that many rows; the full screen is one pass.
  The tile map holds the same tile rows as the bitmap (not those of the whole screen): each pass sets the roles of its own tile rows, as it draws its own pixels.
- Font: one text font, slimmed to the characters of the forms; Noto Sans CJK SC at 24 pixels by default, or any font the application gives.
- Display: the controller (ST7789, ILI9341, GC9A01) and the panel as constants, the pixel format as a type (`Display<B, F>`), on a `Bus` (blocking or DMA, below). See The display.
- Sending: by the crate's software engine, or with the feature `clut-dma` by an engine of the board, as clut_dma. See clut-dma.
- Screen: `Screen::MUI_2BPP`, 240×240 with its zones; on a panel of 240×240, 240×280 or 240×320 (`Panel`), flipped, or turned by 90 or 270 degrees.
- Size or speed: the boards build at opt-level `"z"`, by INTENT.md's limits. On the STM32G0 36,384 bytes, 43 ms for a whole screen, 14 ms for a focus move; with the whole firmware at opt-level 3, 11.6 KiB more, 31 ms and 9 to 10 ms (the times on the code of `fe05110`). For speed, one line in the application: `[profile.release] opt-level = 3`. The whole firmware, not the crate alone: generic code (`Menu`, the bus) compiles in the application's crate, at its opt-level (The display, below: the pixel format). On the STM32G0 with the blocking bus a whole screen takes 178 ms at `"z"`, 129 ms with only the HAL at 3, 68 ms with the whole firmware at 3 (on the code of `d417694`). Where speed pays: OVERVIEW.md, What the measurements say.

## Memory

The screen: one constant of the application, `SCREEN`, with the size and the zones; the memory, `check()` and the constructor take it.

Stable Rust cannot size an array from const generics (`[u8; W / 4 * 8 * ROWS]` in a generic struct does not compile).
So the crate gives the sizes as `const fn`s, and the application declares the memory and lends it:

```rust
static mut BITMAP: [u8; minimal_ui::buffer_len(240, 1)] = [0; minimal_ui::buffer_len(240, 1)];
static mut MAP:    [u8; minimal_ui::map_len(240, 1)]    = [0; minimal_ui::map_len(240, 1)];
static mut TX:     [u8; minimal_ui::tx_len::<Rgb444>(240)] = [0; minimal_ui::tx_len::<Rgb444>(240)];
```

- `BITMAP`: the 2 bpp bitmap, one or two tile rows or the full screen. With the feature `clut-dma` a bitmap of two tile rows is two halves in ping-pong (clut-dma).
- `MAP`: the tile map, a nibble per tile, of the tile rows of the bitmap: `map_len(width_px, tile_rows)` with the `tile_rows` of `buffer_len()`, 15 bytes a tile row at 240 pixels. `Menu::new()` stops on a bitmap that is not whole tile rows, one to all, and on a map of other tile rows than the bitmap's.
  The map is not kept between updates: every update sets it again, a pass at a time, from the zones and the bars of the fields. Writes outside the tile rows of the pass are dropped; the corner tiles of a bar are found from the whole bar, so a bar across two passes has the same corners in each.
- `TX`: the transmit buffer, the colour expansion of at least one pixel row, in the pixel format: RGB444 3 bytes per 2 pixels, 360 bytes at 240 pixels; RGB565 4 bytes per 2 pixels, 480 bytes (`tx_len::<F>()`).
- The menu's own state, in the menu struct: the current form, the focus, the top row of a scroll group, the form and focus to go back to, whether a value is being edited, the user interface. A few bytes each. On the STM32G0 with the DMA bus: display memory 1,215 bytes (bitmap 480, tile map 15, two DMA buffers of 360), stack high-water 3.0 KiB with the demo (OVERVIEW.md); a tile map of the whole screen would be 450 bytes.

The RAM is fixed at build time and visible in the application's source; at 2 bpp the type of the menu has no size parameters, but the width with a picture (4 and 8 bpp: The depth; The picture).
The cluts are in flash (Colours); the application's state is the application's.

## Interface

- The display: an `embedded-hal` `SpiDevice` and a DC `OutputPin`; reset and backlight are the application's.
- The display is on a bus (`Bus`): commands, and pixels a row at a time: `buffer()` gives the buffer to fill, `send()` sends it, `flush()` waits until all is out. `update()` stays synchronous.
- `SpiBus`: the bus on any `embedded-hal` `SpiDevice` and DC pin, one buffer, sent at once.
- A pass goes to the display as a request (`Request`), as the registers of clut_dma: the bitmap from the first pixel of the pass (FB_START), the tile map from the byte with the entry of its first tile and the nibble (MAP_START, MAP_NIBBLE), the active clut (CLUT), the stride (LINE_STRIDE; the map steps stride / 2 entries a tile row), the width and the height (SIZE). `Display::send_pass()` sets the window, then hands the request to the software engine, `display::expand()`: a pixel row at a time into the bus's buffer, then sent, the map read as clut_dma reads it. Every bus uses it; on return the memory of the request is read. The request carries no screen: `expand_row_444()` and `expand_row_565()` take the map by the nibble of the first tile. With the feature `clut-dma`, `Bus::start()` hands the request to an engine of the board (clut-dma).
- A bus with DMA and two buffers, in ping-pong, computes the colours of the next rows while the SPI sends the rows before: against the blocking bus, a whole screen with one tile row a third faster on the ESP32 (`boards/esp32/src/dma_bus.rs`), half on the STM32G0 (`boards/stm32g0/src/dma_bus.rs`, DMA1 by its registers); the figures: OVERVIEW.md. The DMA is the HAL's or the board's; the crate gives the interface.
- The constructor, `Menu::new(&SCREEN, display, mem, &UI)`, takes the screen, the display, the memory (Memory) and the user interface; the theme is light until a `Dark` event. The depth is the type's: `let mut menu: Menu<'_, _, _, _, 2> = Menu::new(…)` at 2 bpp, `Menu<'_, _, _, _, 8, 240, 16>` at 8 bpp in strips of 16 pixel rows of a screen 240 wide. The examples give a type alias per board.
- A user interface is a constant: a set of forms, one text font, the icon font and the status row, `const UI_EN: Ui<State> = Ui { forms: &[…], font: Font(&fonts::TEXT_EN), icons: Font(&fonts::ICON_FONT), status: STATUS }`. The menu shows one user interface; the crate knows no languages.
- One user interface per language: forms, font and language belong together (Latin is set closer than Chinese or Devanagari; a Devanagari font rarely has Chinese). Each language its own layout, its own font, even its own forms.
- Switching the language: `menu.set_ui(&UI_ZH)`; the menu starts at the first form and draws the whole screen, as the mui_2bpp demo restarts its menu and arm_can_tool reboots. The values stay: the state is the application's, the field ids are shared. The place in the menu is not kept.
- Home goes to the first form of the user interface and empties the stack of forms gone from.
- Printing: `print(Print::Braille | Print::Pnm, &mut state, &mut dyn core::fmt::Write)`, with the features `view` and `image` (Remote support). The keys are the application's: it reads them from its UART, USB or modem and turns them into events.

## Forms

The forms are compile-time: typed Rust constants, in flash.

```rust
const MAIN: Form<State> = Form { id: Page::Main, items: &[
    Item::Label  { x: 8, y: 40, text: "SETTINGS" },
    Item::Check  { x: 8, y: 72, id: Flag::Sound, text: "Sound" },
    Item::Number { x: 8, y: 104, id: Num::Volume, min: 0, max: 10, step: 1, wrap: false, format: Format::Decimal },
    Item::Button { x: 8, y: 232, text: "OK", action: Action::Goto(Page::Settings), width: Width::Full },
]};
const _: () = assert!(minimal_ui::check(&UI, &SCREEN));
```

- Coordinates are `u16` pixels.
- The form ids are an enum of the application (`Page`): a button cannot go to a form that does not exist.
- The kind of a field is in the form: `Item::Check`, `Item::Number`, ...
- The field ids are enums of the application, one per kind of value (`Flag`, `Num`, ...), so a form cannot name a field that does not exist, nor a field of the wrong kind.
- No macro, no byte format: mui's fds string becomes a slice of items.

## Kinds of field

The 66 field functions of mui_u8g2 multiply a kind by a width, an edit mode and a focus style in their names (`mui_u8g2_u8_min_max_wm_mud_pi`).
In minimal-ui the kind is the item, width and edit mode are parameters, and the focus style goes:

- The focus styles (`pi`, `pf`, `if`, `fi`: plain, inverted, framed) choose between inverting and framing at 1 bpp.
  In mui_2bpp the focus is a tile colour, and they draw the same: `mui_u8g2_get_pf_flags()` and `mui_u8g2_get_if_flags()` return the flags of `pi`; `fi` is `pi` with a button frame. The frame is a property of the button, not a style.
- Width, as built:
  - buttons: `Width::Min` (mui `wm`, as wide as the text), `Width::Full` (`w1`, the full width of the display);
  - option lines and list lines: a width in pixels in the item (mui `wa`), the text at its right;
  - numbers, checkboxes, radio buttons, choices: as wide as their content; a number as wide as its largest value;
  - bars: a width in pixels, or a pixel per step.
  - mui's `w3` (a third) is not kept: no form of the references uses it.
- Edit mode (`Edit`), for fields with a value, not labels, buttons or checkboxes:
  - `mse`, select: select changes the value (one step up, round to min after max) or activates the field; next and prev move the focus; up and down change the value directly (`Edit::Select`);
  - `mud`, up/down: select enters an edit mode, where next and prev change the value; select again leaves it (`Edit::UpDown`). For devices without up and down: three buttons, or a rotary encoder whose push enters the edit mode.
  - The edit mode follows the input device, so it is one setting for the whole application, at compile time, not a parameter per field (mui_u8g2.c: two buttons only `mse`; four or five buttons prefer `mse`; a push-and-release encoder prefers `mud`). arm_can_tool's original, with a 3-way switch, uses `mud` throughout; the port on the at32f405-app drops the switch for the touch panel and keeps `mud`: a tap enters and leaves the edit mode, which only colours the field, as the drags are the same in either edit mode (Touch, below; STYLE.md §7). The demo uses `mse`.
- Number formats: mui's `u8`, `s8` and `x8` (unsigned, signed, hexadecimal) are one `Number` with a `Format`: `Decimal`, the digits of the value, at the right of the field; `Padded`, zeros in front and a sign if `min` is below 0, as mui; `Hex`, zeros in front. The value an `i16`, not mui's byte, with a `step`: a temperature of 100 to 450 by 5. ±32767 covers temperature, millivolts, rpm and pixels. Not `i32`: a larger value is an `Option`, a larger unit, or a 32-bit address as four bytes.

The kinds: label, text, icon, button (go to, back, exit), checkbox, radio, number, bar, character, option line, choice, list line, list choice, and the scroll group below.

- Button: its width decides its look, no flag. `Width::Min` (as wide as its text, centred on x) is a button: its bar always shows, in the button colour (mui `fi`). `Width::Full` is a line across the screen, a menu entry: its bar shows with the focus only (mui `pi`). mui's `w1_fi`, `wm_if`, `w2_if` are not kept, nor `w2` (half the width less 10 pixels, two buttons in a row): two such buttons share the tile of their corners and show as one bar; no form of the references uses it, and side by side buttons go against the order of the cursor (STYLE.md). Two `Min` buttons in a row still can.
- Number: the bar as wide as the widest value, the digits in it. At its ends held, or with `wrap` round, for a clock; mui always goes round, but a soldering iron at 100 °C must not go to 450 by one key down. Its values a grid: min, min + step, up to max, max on the grid (`check()`). A value off the grid is drawn as it is, not at the nearest grid value as a bar's: the user reads the number; an edit goes to the next grid value up or down. Tested by `tests/number.rs`.
- Bar: as wide as its width, or, without one, a pixel per step to its maximum, times 2 or 4 (scale); with show-value, the number in digits after the bar. Its values a grid: min, min + step, up to max, max on the grid (`check()`). A value off the grid or out of range is drawn at the nearest grid value, ties down, for the slider and the number; the state left. An edit starts from the value shown: a key or a tap one grid step, past an end to the other only with wrap; a drag its steps, held at the ends; a drag of no step writes nothing. Held at an end, a value off the grid takes the value shown, and `changed()` is called. Computed in i32, so no overflow at the ends of i16. The `min` not below 0 (`check()`): the slider is drawn from 0. `bar_value()` in menu.rs. Tested by `tests/bar.rs`.
- No rule (`mui_hline`): the zones of the roles separate the parts of a form.

The text is read only, its text from the state, as the lines of the About form of the mui_2bpp demo ("VRAM 14.6 KB"): `Item::Text { x, y, id: Txt::Vram }`; the trait writes the text, `fn text(&mut self, Txt, &mut impl core::fmt::Write)`, into a pen that draws each glyph as it comes: no buffer, no limit on the length; an empty text draws nothing. A text at the right of its field (a list line) is written twice: once measured, once drawn. For measured values, which any device shows.

## Buttons

All buttons are in the form; the trait has none.

- `Action::Goto(Page)`: go to a form; the form left kept for Back, but to the first form none: nothing is above it. Kept, the form of an OK to the main menu was entered again by a later Back, and the action in its `enter` done once more (Hooks); arm_can_tool's settings were reset twice that way. Tested by `tests/hooks.rs`;
- `Action::Back`: back to the form before, through up to four levels, as mui; with none, the first form;
- `Action::Exit(code)`: leave the menu; the code is an enum of the application.

`update()` returns `Exit(code)`, or nothing. No call back into the menu. After an exit no form is shown and nothing is drawn, by no event (Refresh, Status, Light and Dark included: the colours change, drawn later): the display is the application's; the next key brings back the form that was left, whole (mui's `mui_RestoreForm()`); Home goes to the first form and forgets the form that was left. Tested by `tests/exit.rs`.

## Scrolling

One mechanism for a form larger than the screen: a scroll group.

```rust
Item::Scroll { y: 72, visible: 5, rows: Rows::Items(&[
    Item::Button { x: 8, y: 0, text: "Numbers", action: Action::Goto(Page::Numbers), width: Width::Full },
    Item::Check  { x: 8, y: 0, id: Flag::Rx, text: "RX" },
    Item::Number { x: 8, y: 0, id: Num::Rate, min: 1, max: 9, step: 1, wrap: false, format: Format::Decimal },
    // ...
]) }
```

- The rows: `Rows::Items`, items of any kind, fixed in the form, which stay in the form when chosen; `Rows::Choice { id, options }`, the options of a choice; `Rows::List(id)`, a list from the state. Choice and list rows are radio rows: select sets the choice and goes back to the form before (mui's `opt_radio_child`, `u16_list_child`).
- Each row keeps its own x; its y is computed: the first row at the y of the group, then one bar apart (ascent + descent + 2, rounded up to whole tiles: 32 pixels for Noto 24, 4 tile rows).
- The crate moves the focus through the rows: past the last visible row the group scrolls and draws its rows again; past the last row the focus goes on to the next item, and the group stays where it was (mui goes back to the top): the way back up passes the same rows, a drag down and up returns through the same screens. A group is at its top again when the form is entered, or the focus enters it from above; at its end when the focus enters it from below. One scroll group a form (check()): the menu keeps one scroll position.
- Items outside the group (a title, an OK button) stay where they are.
- A mark shows that there are more rows above or below: an arrow at the right of the group, `expand_less` or `expand_more` of the controls font.
- At compile time: the visible rows fit on the screen.
- It replaces the scrolling inside mui's kinds (`form_scroll_top` and a row index per visible row): the goto lines of `goto_data` with `goto_form`, the children of the option and list parents, and arm_can_tool's own checkbox list (`mui_checkbox_list_w1_pi`), a scroll group of checkboxes.

## Choices and lists from the state

As mui:

- A choice through a screen of its own: `Item::Choose { x, y, id, options, page }` shows the chosen option; select goes to `page`, a form with a scroll group of `Rows::Choice { id, options }` (mui's `u8_opt_parent` with `opt_child`, `opt_radio_child`). For a choice of many options: they show as a list.
- Lists from the state, for what is known only at run time (files on a card, networks seen): `type List`, `fn list_len(&mut self, List) -> u16`, `fn list_text(&mut self, List, u16, &mut dyn Write)`, `fn list_sel(&mut self, List) -> &mut u16` (mui's `u16_list`). `Item::ListLine { x, y, id, width }`, an option line of the list; `Item::ListChoose { x, y, id, page }`, the parent, and `Rows::List(id)` on its page.
- A list may be empty, may shrink, may hold fewer entries than its saved selection (a stale one). The menu never calls `list_text` past the end, never writes an index that is not there, never chooses a row that is not there; the saved selection is written, and `changed` called, only when the user chooses a row, or steps to another entry than the one shown.
  - An empty list: a blank value (a `ListChoose` then has no bar to show the focus); a step does nothing; the picker keeps a focus stop, select goes back, nothing written.
  - A stale selection: the first entry shown, the picker opened on it (the focus put on the group at the entry, the view scrolled to it, at once: a list may be long); the state left. No radio row on.
  - A step on a `ListLine`: from the entry shown; held at it (a step down at entry 0, a list of one), nothing written.
  - A picker that shrank: `Event::Refresh` fits it: the view inside the list (top at most n − visible), the focused row kept if still there, else the last left, in view; the rows of the group drawn again. Select (or up, down) on a removed row before the redraw fits it and chooses nothing: the user selects again. A tap on a slot past the end (a removed row, a slot below a short list) fits it and chooses nothing, never a row nearby. A group with no row in view draws nothing, no mark.
  - The menu knows a list only by `list_len()` now, not by what it drew: a shrink is seen only where it crosses the view; a shrink inside the view, a growth, entries moved at the same length are not. The screen current is the application's: `Event::Refresh` at once after it changes a list (tests `tests/lists.rs`).
- Not kept: mui's goto list from the state (`u16_list_goto`, the first character of a text the form): a scroll group of goto buttons does it.
- The characters of the texts of a list come at run time: they go in the list of run-time characters of the build step.

## Status row

The status row is in the crate, as a role: the zone of `U8G2_ROLE_STATUS`, the top tile rows, above the forms, as the demo menu of mui_2bpp (`demo/menu.c`: signal, Wi-Fi, warning, Bluetooth, battery).
It is not a mechanism of its own: a list of ordinary items, drawn above every form.

```rust
const STATUS: &[Item<App>] = &[
    // none, signal_cellular_alt_1_bar, signal_cellular_alt_2_bar, signal_cellular_alt
    Item::Icon { x: 28,  id: Level::Signal,  icons: " \u{ebdf}\u{ebe3}\u{e202}" },
    // battery_0_bar .. battery_6_bar, battery_full, battery_charging_full
    Item::Icon { x: 192, id: Level::Battery,
                 icons: "\u{ebdc}\u{f09c}\u{f09d}\u{f09e}\u{f09f}\u{f0a0}\u{f0a1}\u{e1a5}\u{e1a3}" },
];
```

- The icon is a kind of item, as a number: its value from the state, `fn level(&mut self, Level) -> u8`.
- The icons are a string, one UTF-8 character per icon; the level takes the n-th character (`chars().nth(n)`); an index out of range draws nothing. As mui's option line, a string whose value chooses the n-th option: an icon is a read-only option line in the icon font.
- The characters are the code points of Material Symbols, in the private use area (U+E000–F8FF), written as escapes with a comment naming the icons. The code points are those of the demo menu (`mui_2bpp/demo/icons.h`, from `font/MaterialSymbolsOutlined.codepoints`).
- A space is no icon: the signal of the demo shows nothing at level 0.
- Drawing is text drawing: one character, in the icon font.
- The build step sees the icons as it sees any text: characters in a string literal of the forms file. The font tool takes the characters of the private use area in the forms from the icon font, the others from the text font; no list of icon names.
- The controls font (checkbox, radio, arrows, the scroll mark) is a fixed set of the crate, made once, not from the forms.
- The event status draws only the tile rows of the list; the form is not drawn.
- The height of the status row: the layout of a new user interface (the template, SKILL.md) has a status row of 24 pixels with 24-pixel icons (Material Symbols at optical size 24, drawn on the pixel grid; baseline 24, the ink in pixel rows 2 to 21, centred), a title of 32, and a back zone of 24 with "Back" centred in it (baseline 272 on 240 × 280, its ink in rows 253 to 271, as in every content row: 24 pixels below the top of its focus box); its focus box, 32 high, reaches 8 pixels above the zone, into rows left spare. On 240 × 280: six content rows, as mui_2bpp's layout, and 8 spare. The status row holds icons only, no text. Icons in the corner span, 32 apart, each in tiles of its own, to colour or flash one alone. Event::Status sends 3 tile rows. The build step's default is `Icons::Px24`; mui_2bpp's 16 pixels and 20-pixel icons stay the reference (`Screen::MUI_2BPP`, the demo menu), its boards with `Icons::Px20` set, their fonts unchanged.
- At compile time: no form reaches into the status zone.

## More on forms and fields

- Home goes to the first form and empties the stack; up and down change a value.
- Back goes back through four forms, as mui; a fifth level forgets the oldest. Each form at the place it was left: the item with the focus, the row and the top row of its scroll group, kept as they are (mui keeps the count of the fields before the focus and replays it as Next, a list's entries one each); a list that shrank fitted, a row past its end the last. A goto enters its form at the place kept for it on the Back stack, the newest, else at its first field: an OK going to the main menu comes back on the row the menu was left from, the forms gone from forgotten, a goto to its own form keeps the focus. mui's cache of cursors is not kept (mui_2bpp never fills it; u8g2's mui fills it for its goto lists, four places written, two read). Tested by `tests/restore.rs`. Back with no form to go back to goes Home, unlike mui, which does nothing: Back always leads somewhere, also after `set_ui()` and `goto()`. (One form was too few: a menu of two levels, arm_can_tool's About and its UTF-8 page, left About's Back with nowhere to go.)
- Partial updates as the demo: the tile rows of the field that had the focus and of the field that has it; the whole screen when a form changes or a list scrolls.
- A key sends whole tile rows: those of the focus bar before and after. No column window (only the tile columns of the focus bars): measured on the STM32G0 with DMA, it saves about 2 ms on a 15 ms update, not noticed, for about 40 lines of code (PLAN.md, phase 4).
- A character missing from the font at run time (a text from the state) draws nothing.

## Forms checked at compile time

A `const fn check(&UI, &SCREEN)` of the crate, a whole user interface at once (it has the font, for the heights and the widths), in a `const _: () = assert!(...)`, makes mistakes build errors, each rule its message (`minimal-ui-demo/tests/check.rs`):

- `check: a user interface without forms`;
- `check: an item lies outside the screen`;
- `check: an item reaches into the status row` (the glyphs of a label, the bar of a field, a pixel higher); `SCREEN` gives the size and the zones, in one place;
- `check: a form has no field the cursor can take`; a form with a picture needs none: the application takes the select and calls `menu.goto()`, and the paths behind that form are not followed;
- `check: min greater than max`; `check: a hexadecimal number below 0`; `check: a number needs step above 0`; `check: a number's max off its grid: min + a multiple of step`; `check: a bar below 0`; `check: a bar needs max and step above 0`; `check: a bar's max off its grid: min + a multiple of step`;
- `check: a choice without options`; `check: a choice of more than 256 options (its index a byte)`; `check: a scroll group without rows`;
- the values of a scroll group's rows as those of the items at the top: a number, a bar, an option;
- `check: a scroll group shows no rows`; `check: the rows of a scroll group do not fit on the screen`.
- `check: an item runs past the right edge`, `check: an item runs past the left edge`: the extent of an item as the menu draws it, from the widths of its texts in the font (a const fn reads the advances; the widest option of an option line or a choice, the number after a bar, a centred button); texts from the state are not known and count nothing. Without it, the number after a bar can run off the screen unseen. The layout is written once: `layout.rs`, a `const fn` per kind of item, where its text and its bar lie; the menu draws by it, the check checks by it, a tap reaches by it.
- The tiles (with STYLE.md): the colours are given by tiles of 8 × 8 pixels, so a field colours the tiles of its bar, rounded out as `roles::mark_bar()` does, and a tile at each side for the corners. `check: an item off the grid of tiles: …`: x a multiple of 8, but for a number (right-aligned), a centred button and an icon. `check: an item reaches into the tiles of a field …`: no item draws in the tiles a field colours (a label too long for its row: it would take the focus colours with the field); two fields may share corner tiles, one has the focus at a time, but two buttons whose bars always show may not. Other overlaps (two labels) are not checked: the preview shows them.

The paths through the forms (without them a form can lose its way back, as arm_can_tool's About did on the board): from the first form, every button and every choice followed, Back keeping `STACK` forms as `menu.rs` does (a goto and a choice keep the form shown, the oldest of four forgotten, a goto to the first form keeps none; a Back and a row of a choice screen go back); every state reached (the form and the forms kept), then from each a way back to the first form:

- `check: a form id used twice`; `check: a button or a choice goes to a form that does not exist`;
- `check: a Back with no form to go back to`: nothing forgotten on the way, e.g. a Back on the first form;
- `check: Back runs out of the forms it keeps: increase STACK (minimal-ui, src/menu.rs), or break a loop of gotos through forms with a Back`: a form forgotten on the way. Either the forms go deeper than `STACK`, or gotos go round through forms with a Back (a form going to itself, two forms going to each other): no `STACK` is enough for those. Which, the author decides.
- `check: a loop with no way back to the first form`: a state from which neither the first form nor an exit can be reached; a form with no way out is the smallest. An OK to the main menu is a loop, and fine.

The form ids are compared by their bytes: stable Rust does not compare generic values (`==`) in a `const fn`; a `Page` without data has one byte pattern per page. The constructor checks ids used twice too, for an application that does not call `check()`. Forms the application enters itself (`Menu::goto`) are not followed: user interfaces entered that way (the test forms of `mui_test`, the own screens, the scroll groups of `tests/scroll.rs`) take `check_layout()`, the layout and the ids without the paths. The paths take some 60 KiB of the compiler's memory, none of the program's; `check()` is for compile time and the PC.

C mui finds none of these before it runs.

## The state

- The application keeps its state in a struct of its own, and lends it to the crate at each call.
- The state implements a trait: for an id, a reference to the value of the right type (`fn flag(&mut self, Flag) -> &mut bool`, `fn num(&mut self, Num) -> &mut u8`, ...).
- No shared variables, no pointers kept between calls: no locks, no `unsafe` in the application.
- The matches on the ids are checked by the compiler: every field has a value, of the right type.
- The fields are those of mui_2bpp: no fields of the application's own, no drawing by the application but a picture (The picture).

## Hooks

Two methods of `App`, empty by default, for an application whose forms do something (arm_can_tool: store the settings, set the clock, a new serial speed at once):

- `fn enter(&mut self, page)`: a form is entered, before it is drawn: by a button, back, home, a choice made, the start, the next key after an exit; mui's `FORM_START`, as arm_can_tool's `MUI_AUX` fields use it. Values set there are drawn with the form (the clock read into its fields). A form entered without the state (`Menu::new`, `set_ui`) gets its call at the next `update()` or `print()`. A refresh enters nothing.
- `fn changed(&mut self, Field)`: a value the menu changed (`Field::Flag`, `Num`, `Sel`, `List` with its id): each step while editing, a touch step, a checkbox, a radio button, a choice row; only when the value is no longer the same (a step held at its end is none). A choice made on its own screen is changed before the form gone back to is entered. A value the application changes itself is not reported.
- The drawing only reads the state: a value out of range (a number past min or max, a bar off its grid, a choice past its options or its list, a character not of the field) is shown clamped (a bar at the nearest grid value) and left as it is; a printed screen (`view`, `image`, the preview) names each such field after the picture, `out of range at y 104`. mui clamps the value when it draws it, unreported. An empty list has no entry to be out of. Tested by `tests/range.rs`. An edit starts from the value shown, as a bar's: a number by a key one step from the end shown, past an end to the other with `wrap`, computed in i32, so no wrap at the ends of i16; by a drag its steps, held at the ends; an option from the first, 256 options all reached; a choice opens its screen at the option shown. Tested by `tests/step.rs`.

The action is in the application, by its page or field id, as in C, where the form names `"XB"` and the muif table has the code. No item, no id type, no redirect: an `enter` that reboots stays on its form. Tested by `tests/hooks.rs`.

## Events and updates

- Events: next, prev, select, home, up, down, refresh, status, light, dark; tap (Touch); back (one form back, as a Back button; the first form when there is none); step { up, size } (the focused value size steps up or down, the same in either edit mode, never entering an edit mode, held at its ends, never wrapping: a number by size, a bar by size times its step, an option or list line by size entries, a character through space, 0-9, A-Z, a-z; so a drag to the right takes a two-entry choice to its second entry and keeps it there); move { down, n } (the focus n fields down or up, rows of a scroll group too, held at the first and the last, never wrapping, never entering an edit mode: a finger dragging down never sees the focus jump to the top; Next and Prev, for keys, wrap as mui does). Back, step and move are the events of a touch panel's relative navigation (touch-nav). The boards map it as the keys of a rotary encoder: a tap Select; a vertical drag Move, or Step in the edit mode (`menu.editing()`; up is more); sideways only the back swipe; notches every 24 pixels from touch-down for both; the step of a value by the speed of the drag, measured on a panel reporting every 13.7 ms: under 35 ms between steps x5, under 70 ms x2, else and the first step of a drag x1; the focus always a field a notch.
- One call: `update(event, &mut state)` applies the event and does a whole update, all passes, before it returns; a frame never mixes old and new values.
- The call blocks while the SPI sends: a whole screen with a bitmap of one tile row 29 to 99 ms by DMA on the boards, a focus move a third of that or less (OVERVIEW.md). A queue, from an interrupt for instance, is the application's.
- What an update sends is one block of pixel rows, the lowest and the highest (`lo_dirty_row`, `hi_dirty_row`; none when the lowest is above the highest; `dirty_rows()`); at 2 bpp rounded out to tile rows, as clut-dma. Each event widens it: a focus move by the rows of the two fields, a value by the rows of the fields of its variable, Status by the status rows, Refresh, a new form, a new user interface, Light and Dark by all of them. An empty span sends nothing (Status on a screen without a status row). No flag for the whole screen: it is the block of all rows. The frames the same as mui_2bpp's references.
- Refresh draws the whole form again, for a value the application changed.
- A value changed: the rows of every field of the form that shows the same variable, not only the field changed: the other radio buttons of a choice, a number and a bar of one variable, an option line and a choice of one `Sel`. The variable is found by the address its id names in the state (`App::flag()`, `num()`, `sel()`, `list_sel()`), compared with its kind and never read through: no comparison of ids, no bound on them. In `notify()`, where `App::changed()` is called: keys, steps, taps. A row of a scroll group of items, its row if shown; a choice or list group of that variable, its rows shown. mui_2bpp draws the whole screen for a radio button; the demo's stop bits send 4 tile rows, not 30. Its reference frames record the whole screen: `tests/demo.rs` and `tests/mui_test.rs` accept fewer rows within the reference's when the screen is the same; with exact rows, the only frames that differ are those of the radio buttons. A value the application changes itself, or a text: `menu.dirty(Dirty::…, state)` marks the rows of its fields, found as a key's change (`Flag`, `Num`, `Sel`, `List` by the address; `Txt` by its id, `Txt: PartialEq`), and `menu.send(state)` sends the marked rows, one block; marks not sent go with the next `update()`. An event needs no `dirty()`. `Dirty` is not `Field`: `App::changed()` gets what the menu changed, `dirty()` what the application changed. Tested by `tests/variable.rs`, `tests/lists.rs`.
- The tile rows of an item and the width of a text are computed at run time, when drawn: a few subtractions and the advances of the glyphs. Stored per item they would need a table per form in the application. The aim: try to spend the same time drawing the next row of pixels as DMA spends sending the current row.

## Touch

`Event::Tap { x, y }`, pixels of the screen (the board turns the coordinates of its touch controller into those of the screen):

- The field: the nearest. Of the selectable items and the visible rows of scroll groups, the one whose bar is nearest in y, then nearest in x (of a list group, every slot of its view, so that a tap past the end, a removed row or below a short list, chooses nothing: Choices and lists from the state); none beyond half a row pitch. None above the content zone (`Screen`'s status and title tile rows): the status row and the title take no tap, though the first field's bar lies within half a pitch of the title's baseline (the demo: the bar from row 55, the title at 48). A row is 32 pixels, some 3.7 mm on a 1.69-inch panel, narrower than a finger: an exact hit would miss often. A tap on a label goes to the field on its line. The reach of an item in x is that of check() (`extent()`, shared).
- The action, whatever the edit mode of the keys: a button acts, a checkbox toggles, a radio button or a row of a choice chooses, a choice opens its screen, at the first tap. A field with a value (option line, list line, number, character, bar) is only selected by the first tap, so a value never changes by accident; a tap on its line once selected steps it, down on the left half of the screen, up on the right half: big targets on a small screen (a hex number is one field, not a field per digit). A tap on another field's line selects that field. The focus moves to the field; an edit mode ends.
- Swipes are the board's: on the AT32F405, up and down next and prev, left and right up and down. The controller in its fast mode (clicks and swipes only): with double click and long press on, it waits after each click.
- `tests/tap.rs`: taps against the same actions by keys.
- Aiming is the weak point of a tap: a row is 3.7 mm, a finger needs some 8 mm. The boards with a touch panel therefore navigate relatively (touch-nav, Events and updates), nothing aimed at, the same in either edit mode: a tap `Select`; a drag up or down `Move`, the focus; a drag left or right `Step`, the value, faster by a fast drag; both held at the ends; a swipe right that starts in the left band (x < 28) `Back`. Values on the horizontal axis: people who tried the user interface changed values by a sideways drag; before, a tap entered the edit mode and a drag up or down stepped the value in it.

## Remote support

For a device that is not on the desk, as arm_can_tool's `screen` and `mui` commands (`doc/REMOTE.md` there):

- print the screen: as braille, 2×4 pixels per character, as `u8g2_print_braille()`; or as a PNM bitmap, P3, the values the display gets (maxval 15 in RGB444, 255 in RGB565), lines of at most 70 characters, framed by a line before and after;
- send events from the console: a key a character, the application's own loop (the boards: `n p s u d h r` next, prev, select, up, down, home, refresh, `t` the theme, `v` the screen as braille, `i` as PNM; other characters ignored); each event applied and drawn before the next. `menu.print()` answers to a `core::fmt::Write`.
- printing only with the features: `view` braille, `image` PNM; without them no printing code in the firmware, and without `image` no colour expansion for a picture. The crate had a console of words (`mui next …`, any prefix), with the printing always in: without them 3.6 KiB less flash on the STM32G0, and 1.8 KiB more without the boards' lines and echo. A character a key is what a board needs.

Printing draws the screen again pass by pass into the printer in place of the SPI, so it works with any buffer.
Braille is for looking: at the console, a device far away. PNM is for documentation: the screens of a manual, exact colours, cut from the console log and turned into PNG on the PC.

## An item draws only in its tile rows

The menu draws menus, and a picture in its region: every item draws only in its tile rows, a picture in the tile rows of its region, and the menu relies on it twice.

- The tile rows of an item: from the tile row where the bar of a field begins (its baseline less the ascent of the text font and the padding of a bar, a pixel of overhang ignored, as `roles::tile_rows()`), `Ui::line_tile_rows` tile rows: 4, 32 pixels, for a font of 24 pixels. A scroll group: from its first row to its last shown, the rows `pitch` pixels, whole tiles, apart. `line_at()` and `item_tile_rows()` in menu.rs.
- The partial updates: a focus move, a value, send the tile rows of the fields (`dirty_field()`, by `line_at()`).
- The passes: a pass draws only the items whose tile rows meet its own (`in_pass()`); an item is drawn in the 4 passes of its line, not in all 30 of a screen of one tile row. `const DRAW_ALL: bool` in menu.rs, false; set true, every item is drawn in every pass, to compare.
- Checked at compile time (`check_layout()`): the bar of every item takes at most `line_tile_rows` tile rows, as the menu finds them. More: its `y` off the grid of tiles (a baseline of 76 instead of 72 puts the bar over 5 tile rows), or a font too tall for the declared height.
- Not checked: a picture that draws outside its region (`draw` in screen coordinates, the frame clipped to its strip or tile row alone).
- Not checked: an item that draws outside its bar. The icons, the controls and the slider of a bar lie within it; a glyph taller than the ascent or descent of its font (the font tool lists them) would not, and the menu would cut it off. Whoever breaks the rule sees it on the screen, and `DRAW_ALL` shows whether the skip is the cause.

## Colours

- The menu always anti-aliased, at every depth; no switching of anti-aliasing. A picture chooses, by its ink: anti-aliased (`Ink::aa`) or solid (`Ink::solid`).
- Two themes, light and dark, by default in the crate's own colours (`themes/default.toml`), black or white text (title, content, back, compact button, slider), greys at rest: the compact button and the slider track CCC with black text or 666 with white (RGB444), a shape against the screen (APCA Lc 17 and 22), the focus inverting the text, black to white or white to black; the status row a softer grey (212121 or E0E0E0); two blues of the iOS hue, 0077EE with white text and AACCFF with black, for the focus and the edit mode, the one dark, the other light, swapped between the themes, so that the edit mode differs from the focus by brightness (APCA Lc 38), not by hue alone; red left to the application. The blues are RGB444 values, chosen by luminance first, the hue after: the text on them APCA Lc 75 ± 5 %, after rounding to RGB444 and to RGB565. The contrasts: STYLE.md §9 and its last section, `docs/style-research.md`, Accessibility.
- The theme files: TOML, the sections `[light]` and `[dark]`, a role `role = ["#FOREGROUND", "#BACKGROUND"]` (the slider: the marker, the track); `focus` is the role inverted. A section left out is the default's; a section given gives the 8 roles: status, title, content, back, focus, edit, button, slider. Derived unless given: the corners (`focus_corner`, `edit_corner`, `button_corner`), the bar's background on the content background; the slider's screen, the content background.
- `tools/minimal-ui-theme [-o THEME.rs] THEME.toml` makes the cluts, by hand, not in the build: the blends, rounded to RGB444 and RGB565; errors (the TOML, a role missing or unknown, a colour), no file; warnings, the file written all the same: APCA Lc, the lowest of RGB888, 565 and 444, text on its background below 60, the slider's marker on its track below 15, the slider's track against the screen below 15, a bar (focus, edit, button) against the screen below 15, the focus against the edit below 30; the back row's background not the content's (seams at the corners of its bars); a corner given whose inside is not the bar's background (a step at the join) or whose outside is not the content background (a patch around the corner), the same colour meaning the same in RGB565 and in RGB444.
- The theme is a type of the application, named in `App`: `type Theme = minimal_ui::DefaultTheme;`, the crate's own, `themes/default.rs` included as the module `default_theme`; or an application's own, its `.rs` a module of the application (`mod theme;`, `type Theme = theme::Theme;`). The `.rs` defines `pub struct Theme` and its `impl minimal_ui::Theme`, the cluts as constants, and the module `inks`. No build script, no variable, no build dependency: each application its own theme, in one workspace. A `.rs` is not checked against its `.toml`: after a change of the `.toml`, the tool is run again. RGB444 rounds a channel to 16 levels: F5F5F5 is EEEEEE on the panel; colours of doubled digits (0077EE, CCCCCC) exact.
- The colours of mui_2bpp (the clut-dma demo, `esp32/main/colors.c`), `themes/mui_2bpp.toml`, only for the tests against mui_2bpp: `tests/mui_2bpp`, whose tests include `themes/mui_2bpp.rs` as a module and name its type, as an application does; its cluts the same bytes as mui_2bpp's. The tool warns: the focus against the edit Lc 0, by hue alone; the slider's track against the screen Lc 7.5 and 8.5.
- The theme event switches at run time: another clut and a redraw of the whole form.
- The colours are per role, as mui_2bpp (`mui_2bpp/README.md`, Roles): status, title, content, back, inverted (the focus), edit, button, the corners of these three, and the slider. A role has a foreground, a background and two blends, at a third and two thirds, mixed in linear light; a tile takes the colours of its role from the tile map.
- The screen has zones by tile rows, as mui_2bpp: status, title, content, back.
- Rounded corners, as mui_2bpp: corner tiles of their own role. mui_2bpp draws a quarter disc of radius 7 in each at run time (`u8g2_MarkBar()`, `u8g2_DrawDisc()`), already anti-aliased: coverage in 4 levels, in integers (`src/u8g2_circle.c`). Here the corners are glyphs: the same levels, computed once.
  - Four quarter circles, one per corner tile, 8×8 pixels at 2 bpp: 64 bytes in flash.
  - Anti-aliased through the corner role: its foreground is the colour of the bar (button, focus, edit), its background the screen; the blends at a third and two thirds come from the clut. No colours more.
  - The box of a button, of the focus and of the edit stays tile colour: the tiles of the bar in the tile map, and four glyphs.
  - A constant of 64 bytes in the crate: the levels `u8g2_DrawDisc()` draws for radius 7, so the corners are the same pixels as mui_2bpp's; a unit test computes them again with its formula. No disc drawing at run time, no font file, no FreeType, no build step in the application.
  - Drawing the menu is then text and tile colours, but for the boxes of the bar and the slider (straight lines, no anti-aliasing needed).
- The cluts of the two themes are constants in flash, the blends computed by `tools/minimal-ui-theme` on the PC, mixed in linear light (stable Rust has no `powf` in a `const`). Switching is a flag, dark or light, the clut chosen at the send; no clut in RAM.
- The colour expansion by the table of a palette: for the 16 pairs of codes the 3 bytes to the display in RGB444 (byte 0 by the first pixel, 4 values; byte 1 by both, 16; byte 2 by the second, 4), 24 bytes on the stack, computed from the clut when the palette of a tile changes, a few times a row. No table in flash: on the ESP32 a table of all palettes in flash was slower (13.3 against 9.0 ms for a whole screen), its reads go through the flash cache. For speed, the crate at opt-level 3 (at opt-level s the expansion took 16.4 ms).
- The RGB444 expansion goes by tile: 12 bytes of the output and 2 of the row a step, each index inside its chunk, so the loop has no bounds checks: on the STM32G0 a tile, its palette unchanged, takes 90 instructions with one bounds check (the map), against 136 with 11 byte by byte; a whole screen 7% faster by DMA, 8% blocking; the expansion alone on the ESP32 a third faster (PLAN.md).
- RGB565: the table of a palette is 16 entries of 4 bytes, the colours of the two codes of a pair, big endian; per nibble 4 bytes copied. Its loop goes byte by byte: by tile it measures no faster, as it has no bounds checks either.
- The clut: 16 entries of 4 colours, one per code (`[[u16; 4]; 16]`). In memory, little endian, the clut of clut_dma and of mui_2bpp: the colour of code c is halfword c of the entry. The crate's cluts go to clut_dma as they are. Two themes in two formats: `LIGHT_444`, `DARK_444` in RGB444, `LIGHT_565`, `DARK_565` in RGB565, the same blends rounded to 5, 6 and 5 bits. The theme's `.rs` places these four, and the eight CLUTs of 4 and 8 bpp, by `minimal_ui::place!`: with the feature `clut-dma`, in the section `.clut`, each aligned to its size rounded up to a power of two, at least 64 bytes (a clut 128, a CLUT of 4 bpp 64, of 8 bpp 128, 256 or 512 by its inks), where the board's linker script puts what clut_dma reads; without, a plain static, no padding.
- The bitmap and the tile map are lent by the application (Memory).

## Fonts

- One text font, Noto Sans CJK SC at 24 pixels by default; the controls font and the icon font of mui_2bpp (Material Symbols), the icons slimmed to those of the status row.
- The font tools are ported to Rust: `fontconv.py` and the slimming to the characters of the forms.
- The source fonts are downloaded once, on the PC, pinned by URL and SHA-256, cached (`~/.cache/minimal-ui/`); not kept in the repository. Noto Sans CJK SC: the official OTF, the same glyphs as mui_2bpp's. Material Symbols: the variable font, its instance set by FreeType; a few pixels of the icons and controls differ from mui_2bpp's static instance (`fonts/README.md`).
- The build step is deterministic: per user interface a pair, the file with its forms and its source font, and a short list of the characters used only at run time; a slimmed font per user interface (`TEXT_EN`, `TEXT_ZH`), each with ASCII for the values. The icon font and the controls font are shared.
- A character the source font lacks is a build error.
- Texts in the form (options as `&[&str]`) the build step sees; characters drawn only at run time (values, read-only texts, lists from the state) go in the list of run-time characters.

## The depth

One minimal-ui at every depth: the state machine, the forms, the layout and the check once; the drawing chosen by the depth of the menu's type, at compile time (CLUT-ENGINE-PLAN.md, "Step 4, the menu").

- The type: `Menu<'a, A, B, F, BPP, W, H>`, `BPP` 2, 4 or 8; at 4 and 8 bpp `W` the screen's width, `H` the strip's height in pixel rows, the application's constants. `Menu::new()` the same at every depth; the binding names the depth: `let mut menu: Menu<'_, _, _, _, 2> = Menu::new(…)`, `Menu<'_, _, _, _, 8, 240, 16>`. `Menu::new()` stops on a W other than the screen's width.
- The drawing: `menu/items.rs` draws each item through a painter, the trait `Paint`: at 2 bpp `Tiles` (`menu/tiles.rs`), the canvas and the tile map; at 4 and 8 bpp `Strip` (`menu/strips.rs`), minimal-draw's `Frame`, its text, its rounded box and frame. A field: its text measured, its bar, then its text on the bar; the text, the control and the slider told the bar beneath (`bar`: the focus, the edit, or none, the zone), for their ink. At 2 bpp the order changes nothing, the levels combined by the larger.
- The memory at 4 and 8 bpp: the bitmap a strip, `Menu::STRIP` bytes (W × H at BPP), or two in ping-pong with the feature clut-dma; no tile map (`map: &mut []`). 240 × 16 at 8 bpp: 3,840 bytes.
- The strips: the dirty rows drawn in strips of H pixel rows from their first row, not always on a tile row, the last cut at their end. Each strip: its rows filled with the background of their zone, the items whose tile rows meet the strip's rows drawn, the strip sent. Any H from 1 to the screen's height gives the same screen (`tests/demo.rs`, strips of 1, 5, 16).
- The colours: the CLUTs of `Theme`, `LIGHT_4BPP_444`, `DARK_4BPP_444`, `LIGHT_8BPP_444`, `DARK_8BPP_444` and the same in RGB565, made by `clut_4()` and `clut_8_with()` from the theme's cluts and inks at compile time; the CLUT of 8 bpp has 64 entries and three per ink. At 8 bpp role r, code c at entry 4r + 3 − c: a zone's text the ink `Ink::aa(4r)`, its background 4r + 3. At 4 bpp the rows content (every zone), focus, focus corner, edit.
- The bars: the tiles the bar takes at 2 bpp, a rounded box of radius 8: the focus in the ink of its corner role, the edit too, at 4 bpp solid (its edge hard). A button without the focus: a frame of 2 pixels in the ink of its zone's text, its text on the zone; with the focus filled. The slider: the track at the ink's third, the marker full; in the slider role, on a bar in the ink of its text. A bar under 2 tile rows, of a font too small for the menu, is not drawn.
- The send: `IndexRequest<BPP>` of minimal-display, the strip's rows, its stride, the width, the height and the CLUT, as clut_dma takes it at 4 and 8 bpp (DEPTH 2 and 3); `expand_index()` the software engine, `Bus::start_index()` with the feature clut-dma, by default the software engine; `Display::send_strip()` as `send_pass()`.
- The print: braille, a dot where the level is 2/3 or full, none for 0 and 1/3, at 4 and 8 bpp in a bar too, no inversion; a braille line of 4 pixel rows across strips. PNM: each index's colour from the CLUT.

### Alternative palettes

Possible extensions to the indexed-colour palettes, distinct from the current `clut_4()` and `clut_8_with()` arrangements:

- **4 bpp:** one background colour. For solid drawing, 15 foreground colours. For anti-aliased drawing, five inks of three entries each: the foreground at 1/3, 2/3 and full coverage. Zero coverage is the common background. The 16 entries are a background and 5 × 3 ink colours, for text and graphics drawn over the same background.
- **8 bpp:** one fixed overlay colour (text or graphics), 64 background colours. Bits 0–5 of the pixel select the background, bits 6–7 the coverage of the overlay (0, 1/3, 2/3, 1). The CLUT at index `(coverage << 6) | background` contains the background colour mixed with the overlay colour at that coverage. The 256 entries take 512 bytes in RGB444 or RGB565. The foreground at full coverage is the same for all 64 backgrounds.

The blends computed in linear light before compilation, rounded to the display's pixel format and stored in flash (in memory accessible to clut_dma for hardware expansion). The expansion is a colour lookup; alpha blending needs no arithmetic at run time. The 8 bpp arrangement provides one overlay colour over a background of 64 colours.

## The display

Three controllers: the ST7789, the ILI9341, the GC9A01. Their window commands are those of MIPI DCS, the same on all three: CASET, RASET, RAMWR, MADCTL, COLMOD. What differs is data, in the crate `minimal-display`, the display layer shared by minimal-ui at every depth, re-exported by minimal-ui's `display.rs` and `clut.rs`:

- `Controller`: the size of the RAM, MADCTL per orientation, BGR or RGB, whether it takes RGB444. `ST7789` (240 x 320, RGB, RGB444), `ILI9341` (240 x 320, BGR, no RGB444 on SPI), `GC9A01` (240 x 240, BGR, RGB444).
- `Panel::new(&controller, width, height, x, y, orientation)`: the glass in the RAM, the offsets given in the normal orientation; the offsets and MADCTL of the other orientations follow. `Normal`, `Flip` (180 degrees), `Rot90`, `Rot270` (columns and rows exchanged, MV). The offsets of u8g2's ST7789 panels are the tests. `Panel::bgr()` for a glass of the other colour order. The named ST7789 panels (`P240X280` and the others) are `Panel::new()` too.
- The start-up as data: a sequence is a slice of commands with their pauses (`&[Cmd]`), the manufacturer's code as the drivers named at each pass it on. Five: `ST7789_ADAFRUIT`, `ILI9341_ADAFRUIT`, `ILI9341_ESPRESSIF`, `GC9A01_ESPRESSIF`, `GC9A01_ADAFRUIT`. Each starts with a software reset (the Sunton board has no reset line) and ends before display on.
- `init(seq, delay)`: the sequence, then COLMOD of the pixel format and MADCTL of the panel. `clear()`: the whole RAM black, outside the panel too (after reset it holds noise; the ILI9341's 320 rows below a screen of 240). `on(delay)`: display on, then 10 ms. The application calls the three in that order.

The pixel format is a type: `Display<B, F: PixelFormat = Rgb444>`, `Menu<'a, A, B, F: PixelFormat = Rgb444, const BPP: u32 = 2, const W: usize = 0, const H: usize = 0>`; the application names it once, `Display::new(bus, panel, Rgb565)`. `PixelFormat`, minimal-display's, is sealed: COLMOD, the bytes of 2 pixels, the expansion, a decoder for the PNM bitmap. `Rgb444` and `Rgb565`. The menu takes the cluts of `A::Theme` in its format: RGB444 or RGB565 by the bytes of 2 pixels, a constant; the other format's cluts are not linked. `Display::new()` stops on RGB444 for a controller without it.

- The two expansions are not generic: `expand_row_444()` and `expand_row_565()`, compiled at minimal-display's opt-level. A firmware links the one of its format only (checked with `nm` on the STM32G0).
- Not a value set at start-up: both expansions linked, a branch a row, 928 bytes more flash, measured. Not a cargo feature: one dependent turning it on switches every crate in the build (feature unification), and each format needs a build of its own, so one test run tests one format. Not a generic expansion: generic code compiles at the opt-level of the board, not the crate's: with the crate at 3 and the board at s, measured 45% slower (PLAN.md, the screen as constants).
- One test build covers both formats: `tests/rgb565.rs` runs the demo menu in RGB444 and in RGB565, every pixel the same clut entry and code in both. The PC model follows COLMOD.

On the boards (the figures: OVERVIEW.md):

- The ILI9341 on the Nucleo-G0B1RE, RGB565: at 32 MHz the times of the ST7789 in RGB565. Its datasheet allows 10 MHz; the board keeps 8 MHz as the default, `SPI_MHZ` sets another. Adafruit's and Espressif's sequences look much the same; Adafruit's is the default.
- The GC9A01 on the Sunton ESP32-2424S012 (ESP32-C3, 160 MHz, SPI 40 MHz): the RAM 240 x 240, RGB444 right. The board check of the demo, in RGB444: 39 frames, the same as mui_2bpp's.

## clut-dma

The crate is the format of clut-dma in software (INTENT.md); with the feature `clut-dma` a board hands the passes to an engine in hardware (`clut_dma.v`: the Tang Nano 20K builds of clut-dma, or an MCU with the engine).

- The hand-off is the request (Interface), with and without the feature: the renderer, the passes and the dirty rows the same.
- `Bus::start::<F>(&Request)`, with the feature: by default the software engine; a board's bus overrides it with its engine, which may return before the request is read. `Bus::flush()` waits until the engine reads no more of the request and the pixels are out; a command comes only after `flush()`. Without the feature `start()` does not exist: an engine that returns early never runs without the waits.
- The order, in `Display::send_pass()`: with ping-pong flush (the request before), window, start, and the menu draws the next pass in the other half while the engine sends; with any other bitmap window, start, flush, as the next pass draws in the same memory. `update()` returns drained: no request crosses a call, and a theme change never reaches a request in flight.
- Ping-pong: a bitmap of two tile rows (not the whole screen) is two halves of one tile row. No switch of its own: the memory lent decides. A whole screen is 30 requests; with the bitmap of the whole screen one, and a partial update one request of its dirty span.
- The half in flight is protected by the order of the display layer, not by the compiler: the canvas clips to the rows of the pass, the map writes to its tile rows. The map halves may share a byte (an odd number of tile columns) or a word (240 pixels, 15 bytes a tile row); the drawing of one half writes such a byte back with the nibble of the other half unchanged, so the engine reads the right entries. Tested on the PC (Tests).
- The cluts: statics of the crate, read in place by both engines, the same data. With the feature each aligned to its size rounded up (clut_dma's address the CLUT register and the index, no adder: a clut of 2 bpp 128 bytes, a CLUT of 4 bpp 64, of 8 bpp 128 to 512; `place!` checks the alignment against the size) and in the section `.clut`, which the board places where its engine reads; without the feature no padding, no section.
- The board's: the registers from the request (FB_START `bitmap`, MAP_START `map`, MAP_NIBBLE `nibble`, CLUT `clut`, LINE_STRIDE `stride`, SIZE `width` by `height`, FORMAT from `F::COLMOD`); fences, so the stores of the drawing are in memory before START and nothing is read early after DONE; the place of the bitmap, the map and `.clut` in memory the engine reads; its `Bus` for the commands, `init()`, `clear()` and `on()`.
- A feature, not a type: the feature adds `start()`, the ping-pong geometry, the waits and the place of the cluts; the bound of `Menu` stays `Bus`. A software bus with the feature sends the same frames, slower by a flush a pass: the tests run so.

## Embassy

The crate stays synchronous. The UI runs in one Embassy task; the application's events come by a channel, its state is shared by a mutex, and the exits go out by a channel.

```rust
#[embassy_executor::task]
async fn ui(mut menu: Board, state: &'static Mutex<RawMutex, State>,
            events: Receiver<'static, RawMutex, Event, 4>,
            exits: Sender<'static, RawMutex, ExitCode, 4>) {
    loop {
        let e = events.receive().await;
        if let Some(code) = menu.update(e, &mut *state.lock().await).unwrap() {
            exits.send(code).await;
        }
    }
}
```

`update()` blocks while the SPI sends, some 30–130 ms for a whole screen (OVERVIEW.md); on its executor nothing else runs meanwhile. In the examples the application's lines come by a channel of console lines, and the `ui` task owns the state. Two examples show how to keep that from the application:

1. The UI on the second core: an executor of its own on core 1 runs the `ui` task; the application's tasks run on core 0. The split of the clut-dma demo's findings: one core for the user interface, the other for the application.
2. The UI at low priority: the `ui` task in the thread-mode executor; the tasks that cannot wait in an interrupt executor at a higher priority, which preempts the UI. For single-core parts.

Both are built and measured (`boards/*/src/bin/embassy.rs`, PLAN.md phase 6): a 1 ms task beside the UI is at most 13 µs late on the G0 at high priority, 0.36 ms on the ESP32's other core (PLAN.md); in the same executor as the UI, 42 ms on the G0 (a whole screen), 233 ms on the ESP32 (PLAN.md).

## The picture

A region of the screen drawn by the application, beside the menu: a graph, a gauge, a trace (CLUT-ENGINE-PLAN.md, "Step 5, Item::Picture"). Not a field: no focus; the keys and touch go to the menu.

- The item: `Item::Picture { x, y, w, h, id }`, the region, `y` its top; `type Picture` in `App`, the ids, `Copy + PartialEq`; in an application without a picture its empty enum, not `()`: no value, so the compiler drops the picture's paths (the demo 148 to 348 bytes of flash). Checked (`check()`): the region on the screen and below the status row; not in a scroll group.
- The call: `App::draw<D, W, H>(&mut self, id, frame: &mut Frame<D, W, H>)`, minimal-draw's frame at the menu's depth, in screen coordinates, not clipped to the region: the application draws inside it. Called in the order of the items, in each strip or pass the region meets: an item before the picture lies under it, an item after over it. `Frame` and `Ink` re-exported by minimal-ui, as `Font`.
- The depth names the frame: the strips and the picture's frame at the menu's `BPP` (`send_strips::<BPP>`), not 4 and 8 by name. A build compiles the application's `draw` at its own depth alone: an ink of 8 bpp only is no error in an 8 bpp build.
- At 4 and 8 bpp: the strip's frame, `Frame<BPP, W, H>`, its rows filled with the background of their zone before.
- At 2 bpp, in the text colour: a `Frame<2, W, 8>` over each tile row of the bitmap the region meets; the region's tiles in the content role, one `mark_tiles()` a pass. minimal-draw writes 2 bpp as the canvas, 4 pixels a byte, the first in the high bits, the code stored `!index & 3`: index 0 the text, 1 two thirds, 2 a third, 3 the background. The canvas and the frame both write the bitmap: the canvas keeps the larger level, the frame follows the ink's rule. A 2 bpp menu with a picture names its width, `Menu<'_, _, _, _, 2, 280>`; a width other than the screen's stops at the first picture drawn (`assert!`). The cost to a 2 bpp application without a picture: 176 bytes of flash on the STM32G0, the branch kept, as `type Picture = ()` lets a picture exist; an empty enum would drop it, not taken.
- The inks: the application's colours, named in its theme (`[light.inks]`, `[dark.inks]`, the same names in both), after the menu's 64 entries of the CLUT; `ink::<D>(inks::NAME)`, in an inline const block, the ink at the depth: at 8 bpp ink n at entry 64 + 3n, the colour and its two blends (`Ink::aa`), at most 64 inks; at 4 bpp the first two, the text and the focus colour, the menu's own rows; at 2 bpp the first, the text; any other a compile error. The inks are the theme's, the application's type `App::Theme`; no CLUT in RAM.
- The change of a picture alone: `menu.dirty(Dirty::Picture(id, first, last), state)` and `menu.send(state)`, pixel rows first to last of the screen, clipped to the region of each picture of that id on the form shown, drawn as an update's; at 2 bpp whole tile rows; the region's rows, the whole picture; the menu's state untouched; a picture not shown, rows outside its region, or first above last, nothing sent. Whole rows: a text in those rows is sent again with them.
- A text over a picture: at 4 and 8 bpp its anti-aliased edge in the blends of the content background; at 2 bpp the larger level, its edge lost in the picture. Where a text lies over a picture, the picture draws the text's background there (SKILL.md).

## Examples, not the crate

Screen blanking after an idle time, buttons on GPIO with debounce and auto-repeat (as arm_can_tool), and the console on a UART are in the examples: they need a clock, pins and a UART, which are the application's.
In the Embassy example they fit the `ui` task: `select` on the channel, a `Timer` and the UART. Only the `ui` task touches the menu.
The board examples build and run: `boards/esp32` (esp-hal 1.2, esp-rtos 0.4) and `boards/stm32g0` (embassy-stm32 0.6), each with a blocking, a DMA and an Embassy variant; their fonts come from the build step.
The example of a picture: `tests/oscilloscope`, a trace of a sine and a harmonic, their phase moving, beside a column of fields (the time base, the volts a division, run and stop, the frames a second); anti-aliased, stopped and running; only the rows of the trace sent, those of the trace shown and of the new one (`Scope::rows()`), so the larger V/div, the fewer rows and the more frames a second; on the PC at 8, 4 and 2 bpp, on the STM32G0 and the AT32F405 with the feature `picture`, 280 × 240 in landscape. Its own package, in the workspace, its theme with inks a module of the application (`theme/oscilloscope.rs`).

## Designing with an agent

The user designs a user interface with an agent, without knowing the details of the crate (INTENT.md). The forms as checked constants already help: a mistake is a build error, a wrong name does not compile. Beside that:

- A preview on the PC: the keys of the boards' console on a model of the display controller (`minimal_ui::sim::preview`): `cargo run -- n n s v` applies the keys and shows the screen as braille, `i` as PNM, `t` the dark theme. Braille is text: the agent reads the screen itself, without a board or a picture. The same drawing and expansion as the board, and the same keys.
- Error messages that name the rule: the checks at compile time panic with a fixed message (`"check: an item lies outside the screen"`, `"check: min greater than max"`, ...), one per rule; stable Rust cannot say which item, so the rule must be clear.
- `SKILL.md`: a skill for an agent, how to write a user interface step by step: the state and its ids, the layout grid in pixels, the items, texts and icons, the traps check() does not catch, the preview.
- `template/`: a user interface on the PC to copy: `forms.rs`, `build.rs` with the font step, the preview. Builds from outside the repository.
- `AGENTS.md`: the map of the repository, the commands and the rules, for an agent working on the crate; it points to SKILL.md for writing a user interface. Beside OVERVIEW.md, the overview for people, written by agents; README.md is the author's.
- Tested once (PLAN.md, phase 7): an agent with SKILL.md, AGENTS.md and the template alone made a menu of five kinds of field that built and looked as asked; its frictions went into SKILL.md and check().

## Tests

- The crate builds for the PC: key sequences in, frames compared with the C frames of mui_2bpp (`mui_test`, in `tests/mui_2bpp`, in mui_2bpp's colours), and the demo menu's with its own (`tests/demo.rs`, written anew by `MINIMAL_UI_BLESS=1`). The forms of mui_test, translated, and of the demo are the test forms.
- The feature `clut-dma`: `cargo test -p minimal-ui-demo --features clut-dma`, and in `tests/mui_2bpp` `cargo test --features clut-dma`, every test through the ping-pong order and `Bus::start()`; `tests/pass.rs`, the requests against the rules of clut_dma with bitmaps of 1, 2, 7 and 30 tile rows and on 35 tile columns: their number, their memory, the clut aligned; the half in flight untouched (its bitmap and its map nibbles compared at the flush), no command while a request is in flight, the next half drawn during the request.
- On the board: the SPI stream on the console (feature `stream`), rebuilt into frames by `tools/board_check.py` and compared with the reference frames; the PNM of the key `i` with the last frame (built with the features `stream` and `image`).
- `check()`: each rule broken once (`tests/check.rs`); the preview's keys (`tests/demo.rs`); minimal-ui's own screens, approved by eye (`tests/own.rs`).
- The picture: a rectangle between two labels, beside two buttons, at 8, 4 and 2 bpp against frames of its own, strips and passes of any height the same screens; `dirty(Dirty::Picture(..))` and `send()` sending the picture's rows alone, or a few of them, clipped to its region, at 2 bpp whole tile rows, the screen that of a whole redraw (`tests/picture.rs`). A form of a picture alone: no event changes it, `goto()` and `send()` the whole menu, Back the picture (`tests/picture.rs`). The oscilloscope's session at 8, 4 and 2 bpp (`tests/oscilloscope/tests/scope.rs`). minimal-draw at 2 bpp: every shape and the text the same indices as at 4 and 8 bpp, whole and in strips (`minimal-draw/tests/bpp2.rs`).
- The screens with a scroll group do not match mui_2bpp's frames, which scroll inside the kinds: their reference frames are made by the crate and approved once by eye.
- No Wokwi.

## Licences shipped

SIL Open Font License 1.1 (Noto Sans CJK), Apache 2.0 (Material Symbols).

## Limits

- Other screens (no status row, 240×280 or 240×320 used whole): `Screen` is a constant of the application; tested, and the grid of SKILL.md extended, when a device needs one.
