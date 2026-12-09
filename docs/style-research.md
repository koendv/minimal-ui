# The style guide: the research

The sources behind STYLE.md, what each says, and whether it applies to minimal-ui.

**Read** means the page itself was read; **secondary** means only summaries or search excerpts of it were seen, and the claim should be checked before it is leaned on.

## Small screens, focus navigation

| source | what it says | for minimal-ui |
|---|---|---|
| Apple HIG, Designing for watchOS (read) | "Minimize the depth of hierarchy in your app's navigation"; quick, glanceable, single-screen interactions; the Digital Crown for vertical navigation | applies: STYLE §1.1, §7.5 |
| Apple HIG, Digital Crown (secondary) | the Crown is the main navigation; presses reserved to the system | applies in part: the encoder of `Edit::UpDown` also presses |
| SAP Fiori for watchOS (secondary) | two to three levels of hierarchy at most | applies: §1.1, the number |
| Wear OS, rotary input and lists (secondary) | rotary input scrolls lists; visual feedback follows the rotation; a scroll indicator | applies: the scroll group's mark does this |
| Tried with users (the author's test) | people asked to change a value dragged sideways, left and right, not a tap then up and down | applies: §7.3, the drags left and right step the value |
| Android TV, focus system (read) | one focused element at a time; focus always visible; states default, focused, pressed, disabled; disabled shown dimmed | applies: one focus as the crate does; disabled: not possible, see STYLE's last section |
| Garmin Connect IQ, UX guidelines, Menus | the page did not load (rendered by script) | not used |
| Android system bars (read) | the status bar holds notification icons and system icons; transparent or translucent, edge-to-edge, "Don't have opaque system bars"; icons styled for contrast, light and dark | contents apply (§8); transparency does not (no content under the status row) |
| Material, Android bars (secondary) | status bar 24 dp, half a 48 dp row | applies: the status row 16 pixels, half a row |
| Android status bar icons (secondary, older guides) | notification icons 24 dp, white silhouettes on transparent, tinted by the system; by convention notifications left, system state right, the battery at the far right | applies: §8, rules 5 and 7 |

## Menus

| source | what it says | for minimal-ui |
|---|---|---|
| Miller 1981, Kiger 1984 (secondary) | deeper menus slower; broad and shallow preferred and faster | applies: §1.2 |
| Larson & Czerwinski 1998; Zaphiris (secondary) | moderate breadth best; both extremes worse | applies: §1.2, "up to about 10" |
| Nielsen, heuristic 6, recognition rather than recall (secondary) | show options; do not make users carry information between screens | applies: §1.3, §3.3 |
| Nielsen, heuristic 1, visibility of system status (secondary) | feedback on what happened | applies: §4.7 |

## Confirmation and actions

| source | what it says | for minimal-ui |
|---|---|---|
| NN/g, Confirmation dialogs (read) | 1 confirm serious, irreversible actions; 2 not routine ones; 3 say the consequence, not "Are you sure"; 4 options that say what happens, not Yes/No; 6 no default Yes; 7 a nonstandard action for the most dangerous | 1–4, 6 apply: §4.3–4.6; 7 not possible (no typed input), and not needed for settings |
| Apple HIG, Writing (read) | "Done" marks the end of a flow | applies by its absence: live settings need no OK (§4.1) |

## Words

| source | what it says | for minimal-ui |
|---|---|---|
| Apple HIG, Writing (read) | small screens require brevity; buttons almost always a verb; one capitalisation applied consistently; settings described for "on"; possessives sparingly | applies: §5 |
| Microsoft, Windows writing style, UI text (read in part) | button text a couple of short words; a specific verb, not "Submit" or "OK"; input-neutral verbs ("select"); no period on buttons, labels, checkboxes | applies: §4.5, §5.2, §5.7 |
| NN/g, UI copy (secondary) | lead with verbs; Back, Next, Undo need none | applies: §5.3 |
| Material and other writing guides (secondary) | sentence case for labels and buttons | applies below the title; titles stay in capitals (the crate's convention) |
| All capitals, readability (secondary) | harder to read than mixed case, the evidence weaker than the consensus | kept for titles only, short; noted for the author |

## Languages

| source | what it says | for minimal-ui |
|---|---|---|
| W3C, Text size in translation (read) | short strings grow most: up to 10 characters 200–300% into European languages; a CJK character counts as two Latin widths; think twice about abbreviations | applies: §5.6, §6.2, §6.3 |

## Conditions of use

| source | what it says | for minimal-ui |
|---|---|---|
| NHTSA visual-manual distraction guidelines, 2013 (secondary) | single glances of 2 s at most, 12 s in total for a task; voluntary, for drivers | applies as a yardstick: §9.1 |
| ISA-101, high-performance HMI (secondary) | a neutral background, colour kept for abnormal states; display hierarchy of up to four levels | applies: the themes neutral at rest, colour for the focus and the edit mode (§9.2); colour for abnormal states only (§10, an application role); the hierarchy agrees with §1.1 |
| ISO 9241-110 (secondary) | the 2006 dialogue principles: suitability for the task, self-descriptiveness, controllability, conformity with expectations, error tolerance, individualisation, learning; revised 2020 as interaction principles (names not seen) | background; no rule cites it |
| FDA, human factors guidance 2016; AAMI HE75 (secondary) | the user interface includes displays; HE75 covers displays and controls | nothing specific found on menus or numeric entry; not used |

## Accessibility

| source | what it says | for minimal-ui |
|---|---|---|
| WCAG 2.x, 1.4.1 use of colour (secondary) | colour not the only means of conveying information | the edit mode differs from focus by brightness (STYLE, last section), §9.3, §10 |
| WCAG 2.x, 1.4.3, 1.4.11, 2.4.7, 2.4.13 (secondary) | text 4.5:1; a component and a focus indicator 3:1 against what is around it; the focus visible, its change 3:1 | measured on the themes, the lowest of RGB888, 565 and 444: text on the screen 18.1:1 and more; white on the blue bar 4.3:1, below 4.5:1; the focus and the edit 2.6:1 apart, below 3:1; a compact button at rest against the screen 1.4:1 (light) and 3.2:1 (dark). Not the yardstick: WCAG 2's ratio overrates dark pairs and underrates white on mid blue; APCA instead |
| APCA 0.0.98G (secondary; the contrast method proposed for WCAG 3, not ratified) | a lightness contrast Lc, by polarity: Lc 75 for body text, 60 for other text, 45 for large text and icons, 30 for anything to be read, 15 the point where a shape starts to disappear | the yardstick: the text on the focus and the edit bars Lc 75 ± 5 %; measured, the lowest of RGB888, 565 and 444: text on the screen 95.9 and more; status 80.2 and more; text on a button 76.0 and more; text on the bars 74.4 to 75.3; the focus and the edit 38.3 apart; the focus against the screen 58.9 (light) and 74.2 (dark); the edit against the screen 18.4 (light) and 34.0 (dark); a compact button or a slider track at rest (CCC, 666) against the screen 17.2 (light) and 21.9 (dark), against the focus 42.2 and 48.1, against the edit 0 and 7.8 |
| Classic Mac, Human Interface Guidelines 1992 (secondary) | design in black and white first; colour not the only carrier of information; selection by inversion | applies: §9.2, the themes neutral at rest, the focus and the edit apart by brightness; the focus inverts the text of a compact button and the marker of a slider |

## Not looked at

Pebble design guides; test equipment and camera menus (no public guides found); glove use (touch-nav aims at nothing, so target sizes do not apply).
