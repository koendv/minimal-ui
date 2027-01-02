# minimal-ui: the style guide

SKILL.md says how to write a user interface that builds; this guide, how to make it a good one: how to structure the menu, what goes on a form, which item to take, what to write.
It does not repeat SKILL.md: the grid, the coordinates and the API are there.

The rules are numbered, each MUST, SHOULD or AVOID, with the reason and, in brackets, the source; the sources are in `docs/style-research.md`.
Most can be checked by reading `forms.rs` or the preview.

The medium, in one paragraph: text in one font and one size, in the colours of two themes, fixed at build time; a cursor moved through the fields in the order of `items`, by keys, a rotary encoder or touch, never aimed at; values applied as they change, through `App::changed`.
The guidelines for that medium are those of watches, TV remotes and instruments, not of phones.

Colour comes in tiles of 8 × 8 pixels: each tile takes the colours of its role (the zone, the focus, the edit, a button) from the tile map.
So the layout is on a grid of 8: a row of 32 pixels per field is 4 tile rows, and a field whose tiles are its own can take a colour of its own, the focus or the edit, without colouring its neighbours (§2, rule 9).
The status row and the back zone are 24 pixels, the title a row of 32; the content rows between, by the height of the screen, with 8 pixels left above Back for its focus box (the sizes of the ST7789's panels, and of a GC9A01; the baselines are in SKILL.md):

| screen | rows of 32 |
|---|---|
| 240 × 240, square | 4 |
| 240 × 280 | 6 |
| 240 × 320 | 7 |
| 240 × 240, round (GC9A01) | 4 |

A GC9A01 display: assume 240 × 240 and round, and ask the user to confirm (SKILL.md, step 0). The screen is the whole glass; the zones keep off its edge, the circle sets the span of each row, and the icons and Back are centred.

(mui_2bpp's layout, a status row of 16 pixels and 20-pixel icons, is kept only by the crate's tests, those against mui_2bpp's C frames among them; every user interface takes this grid, the demo menu too, and on a panel with rounded corners the corner span of SKILL.md, step 0.)

## 1. The menu

Items: `Button` (`Action::Goto`, `Action::Back`, `Action::Exit`), `Scroll`, `Choose`, the first form.

1. **SHOULD** keep the menu two or three forms deep from the first form; a choice screen counts as a level. A level more is a level the user must keep in mind, and the way back is one Back a level. [Apple watchOS: "minimize the depth of hierarchy"; 2–3 levels: SAP Fiori for watchOS, secondary]
2. **SHOULD** prefer a longer first form, in a scroll group, to a deeper menu: up to about 10 entries, those of the rows seen first the most used. Broad and shallow menus are faster than narrow and deep ones, up to a moderate breadth. [menu research, Miller 1981, Kiger 1984, Larson & Czerwinski 1998, secondary]
3. **MUST** name each entry of a menu after what the user finds behind it, the same words as the title of the form it opens (entry "Display", title "DISPLAY"). Recognition, not recall. [Nielsen, heuristic 6]
4. **SHOULD** order the entries by use: what is changed daily first, maintenance (presets, reset, clock) and About last.
5. **SHOULD** group by what the user thinks of together, not by how the firmware is built: one form a subject (the serial ports, the display), not one a module.
6. **MUST** keep each setting in one place. Two forms that change the same value confuse.
7. Depth is limited by `STACK` (minimal-ui, `src/menu.rs`, 4 by default): `check()` reports `Back runs out of the forms it keeps` when the menu is deeper. The fix is first a shallower menu (rule 1); raising `STACK` is the author's decision, not the agent's.
8. **SHOULD** use a scroll group for a list of like rows (entries of a menu, checkboxes of services); a second form for a second subject. **AVOID** "More…" or "Page 2" forms: they hide a part of the same list.

## 2. A form

Items: the title `Label`, the fields, the back row.

1. **MUST** give every form a title, one `Label` in the title zone, in capitals, a noun: what the form is about ("SERIAL", "CLOCK"), not what to do. Capitals for titles, sentence case below: a convention of the crate, applied the same way on every form. [Apple writing: "adopt capitalization rules … then apply them consistently"]
2. **SHOULD** keep the title short: one line, at most about 12 Latin letters or 8 CJK characters, so that it fits in every language.
3. **MUST** put a way back on every form that is not the first, in the back zone, with the same text on every form ("Back"), as `Width::Full`, the look of every way between forms: its text at the start of the corner span, x 8 on a rectangular panel, x 48 on corners of 45; on a GC9A01 centred, `Width::Min` at x 120 (SKILL.md, step 0); centred too on a user interface for panels of several corners, as the demo menu, which fits them all. A choice screen needs none: choosing goes back.
4. **SHOULD** put on a form only what fits in its content rows (4, 6 or 7, by the screen). More of the same: a scroll group. More of something else: a second form.
5. **MUST** order the fields from top to bottom as they are drawn: `items` is the order of the cursor, and next must move down the screen. The exception is the confirmation form (§4, rule 6).
6. **SHOULD** put the most used or the most important field first: the first field has the focus when the form is entered. Back puts the focus where it was.
7. **SHOULD** keep a form to one kind of row: settings (label left, value right), or a menu (`Width::Full` buttons), or information (`Text`). A button that leads further on a form of settings goes last, above the back row, and to a subject of its own with its own name (a "Calibrate" line on a SENSOR form), not to the rest of the same list (§1.8).
8. **AVOID** read-only rows among settings: the cursor skips them, and the eye does not. Put measured values on a form of their own (About, Status).
9. **MUST** give every field tiles of its own. A field colours the tiles of its box, rounded out to whole tiles, and one tile more at each side for the rounded corners: from pixel `(x / 8 − 1) × 8`, x − 8 when x is a multiple of 8. Nothing else may reach into them, not its label, not a second field on the row; else that text takes the focus colours with the field. So: labels and fields start at an x that is a multiple of 8 (a right-aligned `Number` excepted: its right edge, 224, or on a GC9A01 by the row (SKILL.md), is on the grid). `check()` stops the build on both: `an item off the grid of tiles`, `an item reaches into the tiles of a field`.

## 3. Which item

| to set | take | not |
|---|---|---|
| on or off | `Check` | an `Option` "On" / "Off" |
| one of 2 or 3, short, seen together | two or three `Radio`s on one row | |
| one of up to about 10, short | `Option` (steps through them in place) | |
| one of many, or long texts | `Choose` with a choice screen | an `Option` the user steps through 12 times |
| a number with an exact value (an address, minutes) | `Number` | |
| a level, where the amount matters and the exact value not (brightness, volume) | `Bar`, `value: false` | a `Number` |
| a level whose value matters too | `Bar`, `value: true` | |
| a list known only at run time | `ListLine` or `ListChoose` | |
| go to a form | `Button`, `Width::Full` | |
| an action of its own on a form (Set clock, Reboot) | `Button`, `Width::Full` in a content row, or `Width::Min` | |
| a measured value | `Text` | a `Label` changed at run time |

1. **MUST** label a `Check` for the state when checked: "Logging", "Swap buttons", not "Logging off" or "Enable/disable logging". [Apple writing: "describe what it does when turned on, and people can infer the opposite"]
2. **SHOULD** use an `Option` only when stepping through all choices is short: about 10 at most, and for `Edit::Select` (select steps, round after the last) fewer. More choices: a `Choose`. An ordered scale whose usual values sit a few steps apart (baud rates) may stay an `Option` up to about 20 entries; beyond, a `Choose`. [Wear OS, Android TV: lists scroll with up/down, select picks]
3. **SHOULD** show a value in the user's units, as an `Option` of texts, not a `Number` of codes: a rotation as "0°", "90°", "180°", "270°", not 0 to 3. A code to look up is recall. [Nielsen, heuristic 6]
4. **SHOULD** give a `Number` a range that allows only valid values (`min`, `max`); a value that depends on another (the day on the month) is checked in `changed`.
5. **SHOULD NOT** wrap (`wrap: true`) a level: from loudest to silent in one step surprises. Wrap a cyclic value only (a direction, an hour).
6. **SHOULD** make values that belong together (a date and a time) edits of a copy, applied by one button ("Set clock"), not live one by one: a clock set field by field passes through invalid times. arm_can_tool's CLOCK does this: `enter` copies, the button's form applies.

## 4. Values and actions

Items: all fields; `App::changed`, `App::enter`.

1. Every change is applied at once, through `changed`; there is no OK and no Cancel on a form of settings. **MUST NOT** add an OK button to a form of settings whose values are already applied: it suggests that Back throws them away. [Apple: "Done" marks the end of a flow; here there is no flow]
2. **SHOULD** apply a change that the user sees or hears (brightness, volume) at each step, in `changed`, so that the result is the feedback.
3. **MUST** give an action that cannot be undone a confirmation form: reset to the defaults, store over a preset, recall a preset over the current settings, erase, reboot. There is no undo in minimal-ui. **MUST NOT** confirm routine actions: the user learns to press through. [NN/g, confirmation dialogs, rules 1, 2]
4. **MUST** say on the confirmation form what will happen, in its title and a `Label`: "RESET", "All settings to default". **AVOID** "Are you sure?". [NN/g, rule 3]
5. **MUST** name the confirm button by its action, a verb: "Reset", "Store", "Reboot", not "OK" or "Yes". [NN/g, rule 4; Microsoft: "use a verb corresponding to the user action"; Apple writing: "almost always best to use a verb"]
6. **MUST** give the focus to the safe choice when the confirmation form is entered: list the Back button first in `items`, the confirm button after it. The first field has the focus on entry. [NN/g, rule 6: "avoid … a default Yes answer"]
7. **SHOULD** show the result of an action that has no visible effect (stored, recalled): a form with the title of the subject and one `Label` in the past tense ("Stored in preset 3"), and one button: "OK", a goto to the first form, or "Back", `Action::Back`. [Nielsen, heuristic 1: visibility of system status]
8. **SHOULD** let an action happen in `enter` of the form that says it is done (rule 7): the action and its feedback are one. An action that cannot be undone reaches that form only through its confirmation form (rule 3): SETTINGS → STORE? → STORED.
9. **MUST** leave a form whose `enter` changes something (stores, resets, sets the clock) by a goto to the first form or by `Action::Back` only. Any other button keeps the form, and a later Back enters it again and does the action again, unseen. After a confirmation form use the goto to the first form: Back returns to the question. A form whose `enter` only reads (the clock, the free RAM) may have any button. `check()` cannot see what `enter` does.

Do:
```rust
// SETTINGS: Reset goes to a confirmation
Item::Button { x: 8, y: 176, text: "Reset", action: Action::Goto(Page::ResetAsk), width: Width::Full },
// RESET: Back first, so it has the focus; the button says what it does
Form { id: Page::ResetAsk, items: &[
    Item::Label { x: 8, y: 48, text: "RESET" },
    Item::Button { x: 8, y: 272, text: "Back", action: Action::Back, width: Width::Full },
    Item::Label { x: 8, y: 80, text: "All settings" },
    Item::Label { x: 8, y: 112, text: "to default" },
    Item::Button { x: 8, y: 144, text: "Reset", action: Action::Goto(Page::ResetDone), width: Width::Full },
]},
```
Don't:
```rust
// the defaults are loaded in enter(ResetDone): one press, no way back
Item::Button { x: 8, y: 176, text: "Reset", action: Action::Goto(Page::ResetDone), width: Width::Full },
// a confirmation that says nothing, with the focus on yes
Item::Button { x: 8, y: 144, text: "OK", action: Action::Goto(Page::ResetDone), width: Width::Full },
Item::Button { x: 8, y: 272, text: "Back", action: Action::Back, width: Width::Full },
```

## 5. Words

Items: every `text`, `label`, `options`.

1. **MUST** apply one capitalisation everywhere: titles in capitals; labels, buttons and options in sentence case ("Swap buttons", not "Swap Buttons" or "swap buttons"); acronyms as acronyms ("RTT", "SWO", "USB", "CAN"); product names as they are written. [Apple writing: consistency]
2. **MUST** keep texts short: a label one to three words, a button one or two. A screen 240 pixels wide holds about 17 Latin letters a row, 9 CJK characters; a label shares its row with a field. [Apple writing: "small screens require brevity"; Microsoft: "a couple short words"]
3. **SHOULD** use nouns for settings ("Brightness"), verbs for actions ("Store", "Set clock"). The well known navigation words need no verb: "Back". [Apple writing; NN/g, UI copy]
4. **MUST** use the same word for the same thing on every form and in every place: the entry, the title, the label. arm_can_tool's "CAN bus" and "CANBUS" are one thing, so one word.
5. **SHOULD** write units once, where they are read: in the option texts ("500 kbit/s"), after a `Text`'s value ("12 KB"), or in the label when a `Number` has none of its own: "Sleep (min)". **AVOID** a bare number whose unit the user must know.
6. **SHOULD** use the abbreviations of the domain that every user knows (RAM, ms, kbit/s) and no others; **AVOID** abbreviations made to fit (`"lua autoexec"` → "Run Lua at start"). Abbreviations do not translate. [W3C, text size: "think twice about abbreviations"]
7. **AVOID** punctuation at the end of a label or a button, and colons after labels: the column says it is a label. [Microsoft: no period on buttons, labels, checkboxes]
8. **AVOID** "my", "your", and the device restated in its own labels ("Device brightness": "Brightness"). The product's name as the first form's title, and on About, is fine. [Apple writing: possessives]
9. **SHOULD** write the name of each language in that language, in the language option: "English", "中文". The user who cannot read the current language can still find their own.

## 6. Languages

Items: one `Ui` a language; `build.rs`.

1. **MUST** give every language the same forms, the same items in the same order, only the texts differ: one macro or one function over a table of texts, as `demo/arm_can_tool.rs` (`tool_ui!`, `Texts`). Then a user who knows one menu knows them all.
2. **MUST** check every form in every language in the preview. Text grows in translation, the short most of all: up to 200–300% for strings under 10 Latin letters into European languages; a CJK character is about two Latin letters wide. [W3C, text size in translation]
3. **MUST** leave room for the longest translation in the row: the label ends before the first tile its field colours (§2, rule 9). `check()` measures it, with the font, for the `Ui` it is given: **MUST** call it for the `Ui` of every language (`const _: () = assert!(minimal_ui::check(&UI_ZH, &SCREEN));`).
4. **SHOULD**, when a translation does not fit, shorten the text in that language, not the layout of all languages; failing that, move the field down a row under its label.

## 7. Input devices

Items: `const EDIT`; touch-nav.

1. **MUST** choose `EDIT` after the keys, for the whole user interface: `Edit::UpDown` for three keys and a rotary encoder with a push; `Edit::Select` for four or five keys, and for a touch panel alone. Touch works the same with either (rule 3); only a tap on a value differs: with `Select` a step up, with `UpDown` the edit mode. [mui_u8g2.c; DESIGN.md; touch-nav]
2. With `Edit::UpDown`, select enters an edit mode and next/prev change the value: **SHOULD** keep a form's fields few, so that the user does not lose which field is in its edit mode. The edit mode is a light bar after the dark focus (in the dark theme the other way round): told from the focus by brightness, not by a mark (see the end).
3. With touch (touch-nav), nothing is aimed at: the rows need not be finger-sized, and **MUST NOT** be made larger for touch. A drag up or down moves the focus in the order of `items`: rule 2.5 matters more, a field out of order jumps against the finger. A drag left or right steps the focused value, right is more, faster with a fast drag: a field with a long range (a year) is still quick to set, a short list best taken slowly. Both drags are held at the ends, never wrapping: the screen never jumps against the finger. A tap selects. People who tried the user interface changed values by a sideways drag unasked. Back is the swipe from the left edge (a touch that starts in the left band, x < 28 on the 240-pixel panels), and the Back button stays: a user who does not know the swipe needs it. [touch-nav; Apple Watch, Wear OS; tried with users]
4. **SHOULD** give a form one focus path that works with every device: no field reachable only by up/down, no action only by a touch.
5. With a rotary encoder, **SHOULD** keep values of many steps (0 to 255) as a `Bar` with a sensible `step`, or a `Number` with a sensible `step`: turning 255 detents is not an interface. [Wear OS rotary input; Apple Digital Crown]

## 8. The status row

Items: `Ui.status`, `Item::Icon`.

1. **SHOULD** show only what the user watches while working: the battery, the link (Wi-Fi, Bluetooth, signal), a warning. Not what is in a form.
2. **MUST** use the usual Material Symbols for the usual meanings (the battery, the Wi-Fi, the warning of SKILL.md); **AVOID** icons of your own meaning: there is no room for a label.
3. **SHOULD** show nothing, a space in `icons`, for a state that needs no attention (no warning); not an icon of "all well".
4. **SHOULD** keep the icons in fixed places, the same on every form and every language: a battery that moves is a different icon.
5. **MUST** place them as Android does: system state on the right, the battery at the far right, signal and Wi-Fi before it; the device's own events (a warning, a notification) on the left. [Android status bar convention, secondary]
6. **MUST** keep them in the corner span of the panel and give each tiles of its own: 24-pixel icons in a status row of 24, from the end of the span 32 apart (SKILL.md: 168, 136, 104, 72 on corners of 45 pixels; 208 down to 16 on a rectangular panel; three on a GC9A01, 4 pixels apart: 80, 108, 136; more than the places, or a user interface for panels of several corners: 4 pixels apart in the span of corners of 45, the demo menu's five at 48, 76 and 112, 140, 168), a free tile between two (4 pixels apart: a tile edge in each gap), so that one icon can be coloured or flashed alone (a role, §10). `check()` stops the build on two icons that share a tile.
7. **SHOULD** use the icons as single-colour silhouettes, as the font draws them: the status row's colours, no colour of their own but by a role. [Android notification icons: white silhouettes, tinted by the system]

## 9. Conditions of use

1. **SHOULD** expect the user to glance, not to read: a form understood in about two seconds, a task in a few forms. [NHTSA visual-manual guidelines: glances of 2 s at most, a task of 12 s at most, for drivers; ISA-101, secondary]
2. **SHOULD** let the user switch the theme (`Event::Light`, `Event::Dark`), in the display settings, when the device is used both in daylight and in the dark; the themes' colours are the theme's, not the forms': the crate's default (`minimal-ui/themes/default.toml`), or a theme of the application's own (DESIGN.md, Colours; `tools/minimal-ui-theme` warns on low contrast, enforces nothing). Advice for a theme of its own, as the default does: colour for state, the rest neutral; black or white text; greys at rest (compact button, slider track) that the focus inverts; the focus the strongest bar, the edit mode apart from it by brightness, not by hue alone; red left to the application (§10). The default: the status row a softer grey; CCC with black text, 666 with white at rest; two blues of the iOS hue for the focus and the edit mode, 0077EE with white text and AACCFF with black, the one dark, the other light, swapped between the themes. [ISA-101: a neutral background; Classic Mac: black and white first, selection by inversion]
3. **MUST** say a warning in words or by its icon, never by colour alone (§10). [WCAG 1.4.1]

## 10. Colour for attention

A field can be given a colour of its own to call attention to it: a role of the application, beside the crate's, in the tiles of the field.
There are at most 16 roles, and the crate uses 11: 5 are left. A role drawn as a bar with rounded corners takes two, the bar and its corners.
There is no API for it yet (see the end): these rules are for when the author has added one.

1. **MUST NOT** add a role: that is the author's decision. An agent that needs one says so.
2. **MUST** give a role one meaning ("out of range", "not saved"), the same on every form. Each meaning costs a role.
3. **SHOULD** use it for what is abnormal only, and rarely: a colour that is everywhere calls attention to nothing. [ISA-101: colour kept for abnormal states, secondary]
4. **MUST** say it in words or by an icon too: the value, a `Text`, the warning in the status row. [WCAG 1.4.1]
5. **MUST** give the role its colours in both themes.
6. **MUST** keep the field's tiles its own (§2, rule 9): else the colour runs into the label.

## Before handing over

`check()` passes, and then, in the preview, for every form and every language (`cargo run -- … v`, `image` for colours):

- [ ] Every form has a title, in capitals; every form but the first has a Back in the back zone (choice screens, and forms that say an action is done, excepted).
- [ ] The menu is at most three forms deep; no "More…" forms.
- [ ] The fields are in `items` in the order they are drawn, top to bottom; next walks down the screen.
- [ ] `check()` is called for the `Ui` of every language (§6, rule 3): the grid of tiles and the tiles of the fields are checked in each.
- [ ] No text from the state (`text()`, `list_text()`) runs off the screen at its longest.
- [ ] Every action that cannot be undone has a confirmation form, Back first, a verb on the button; nothing routine has one.
- [ ] Every action without a visible effect has a form that says it was done.
- [ ] Every form whose `enter` changes something has only a goto to the first form or `Action::Back`: any other button keeps the form on the Back stack, and a later Back enters it again and does the action a second time (§4, rule 9).
- [ ] One word for one thing; the same capitalisation everywhere; units on every number.
- [ ] Every language has the same forms and the same items.
- [ ] Every value is in the user's units, not a code.
- [ ] The focus has been walked through every field of every form (`n` and `v`), and every edit mode looked at with `image`.

## Not possible in minimal-ui

For the author; the agent does not work around these.

- **The edit mode has no mark of its own.** The focus and the edit mode differ by brightness, APCA Lc 38 (a dark bar and a light one), not by hue alone, which WCAG 1.4.1 (use of colour) asks; a user who only glances may still not tell them apart. A mark beside the field in its edit mode would be a second cue. The light edit bar against the light screen is Lc 18, just above Lc 15, where a shape starts to disappear: the edit mode is always entered from the focus, a change of Lc 38 of the field's own pixels. Against a compact button or a slider track at rest the edit bar differs by hue alone (APCA Lc 0 light, 8 dark), the same polarity of the text: the inversion tells the focus from rest, not the edit mode.
- **No undo.** Values are applied as they change; a confirmation form is the only protection against a mistaken action (§4).
- **No disabled state.** A field that cannot be changed now (a speed while the port is off) is still a field; the guidelines show it dimmed and skip it [Android TV focus system]. Today: leave it, or put it on a form reached only when it applies.
- **One text size.** No smaller secondary text (a hint under a label, a unit in small type).
- **No colour of the application's own.** The tile format allows a role of the application (16 roles at most, 11 used, a rounded bar taking two), but no form or method gives a field one yet (§10). For a new bar role, `mark_bar` finds the corner role as role + 4, true of the focus, edit and button only.
- **Capitals for titles.** Most current guides prefer sentence case everywhere and find all capitals slower to read [secondary]; the crate's convention is kept, and applied consistently, which is what Apple's guide asks.
