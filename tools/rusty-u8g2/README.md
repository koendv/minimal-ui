# rusty-u8g2

rusty-u8g2 is a port to Rust of the drawing of u8g2 and of the anti-aliased line and circle of mui_2bpp. The port is a reference. The port reproduces the C exactly, the quirks included. A later step adapts the drawing into the `Canvas` of minimal-ui and tests the result against the same frames. After the port, no work on the drawings of minimal-ui needs C.

The crate is not published. The licence is BSD-2-Clause, the licence of u8g2 and of mui_2bpp (LICENSE). No code of the crate is in the crate minimal-ui. STYLE.md gives the rules for a change of the port.

## The sources

- **u8g2**: https://github.com/olikraus/u8g2, commit `d6c8499c`, plain and unpatched. The files: `u8g2_line.c`, `u8g2_circle.c`, `u8g2_box.c`, `u8g2_arc.c`, `u8g2_hvline.c`, `u8g2_intersection.c`, `u8g2_ll_hvline.c`, `u8g2_setup.c`, `u8g2_buffer.c`. The configuration is the default of `u8g2.h`: `U8G2_16BIT`, `U8G2_WITH_INTERSECTION`, `U8G2_WITH_CLIP_WINDOW_SUPPORT`, `U8G2_WITH_HVLINE_SPEED_OPTIMIZATION`. The rotation is `U8G2_R0`. The buffer layout is `u8g2_ll_hvline_vertical_top_lsb`, the layout of u8g2's ST7789 and GC9A01 setups.
- **mui_2bpp**: clut-dma, `mui_2bpp/src`, commit `4a818a7`. The files: `u8g2_line.c` (Xiaolin Wu's line), `u8g2_circle.c` (circle and disc by coverage), and from `u8g2_2bpp.c` the page buffer, `u8g2_DrawPixelLevel` and `u8g2_DrawBox`.

## The modules

| module | C | struct |
|---|---|---|
| `u8g2` | u8g2, 1 bit per pixel | `U8g2`: the fields of `struct u8g2_struct` the drawing uses, the buffer and the frame borrowed |
| `mui_2bpp` | mui_2bpp, 2 bits per pixel | `U8g2<W, H, PAGE_ROWS>`: the macros `U8G2_DISPLAY_WIDTH`, `U8G2_DISPLAY_HEIGHT` and `U8G2_PAGE_ROWS` as const parameters |
| `case` | | the cases of the tests and of the C reference, and the runners |

A Rust function has the name of the C function in snake case: `u8g2_DrawLine` is `u8g2_draw_line`. A static C function whose name differs from a public one only in case loses the prefix `u8g2_`: the static `u8g2_draw_circle` is `draw_circle`. The display is a frame of the whole screen in the layout of the buffer: `u8x8_DrawTile` copies the tiles into the frame.

## The tests

`cargo test -p rusty-u8g2` draws every case at 3 page heights and compares each frame with the frame of the C, byte for byte. The screen is 80 x 64 pixels. The page heights are 8 tile rows (the whole screen as one page), 1 tile row, and 3 tile rows (the last page 2 tile rows).

| module | cases | frames | time of the test |
|---|---|---|---|
| `u8g2` | 1389 | 4167 | 0.08 s |
| `mui_2bpp` | 610 | 1830 | 0.02 s |

The times are measured on the PC of the author, with the test profile of the workspace (opt-level 2, overflow checks on).

A failing case prints the case and 3 pictures side by side, a character per pixel: the frame of the C, the frame of the port, and the difference (`^`). A panic of the port in a case counts as a failure.

## The reference data

`make -C tools/rusty-u8g2/ref` makes the reference data again. The Makefile needs `~/src/u8g2` (a git tree with commit `d6c8499c`), `~/src/clut-dma/mui_2bpp`, a C compiler, python3 and cargo. `U8G2=` and `MUI_2BPP=` give other paths. The steps:

1. `git archive` extracts the `csrc` of u8g2 at `d6c8499c` into `ref/build/`.
2. The Makefile builds `ref/u8g2_ref.c` once, and `ref/mui_2bpp_ref.c` once per page height, because `U8G2_PAGE_ROWS` is a macro of mui_2bpp.
3. `cargo run -p rusty-u8g2 --bin cases` writes the list of cases, a line per case.
4. The C programs draw every case and write the frames, under `timeout`.
5. `ref/index.py` writes `ref/data/u8g2.txt` and `ref/data/u8g2.bin`, and the same for `mui_2bpp`.

The `.txt` file has a line per frame: the number of the case, the page height in tile rows, the SHA-256 of the frame, and the case. The `.bin` file holds the frames in the same order, 640 bytes a frame for u8g2, 1280 bytes for mui_2bpp. The `.txt` file shows in `git diff` which cases changed. The `.bin` file gives the frame of the C for the printout of a failing case, without C.

| file | bytes | bytes after zlib, level 6 |
|---|---|---|
| `u8g2.bin` | 2666880 | 33606 |
| `u8g2.txt` | 378591 | 67218 |
| `mui_2bpp.bin` | 2342400 | 25008 |
| `mui_2bpp.txt` | 159654 | 27123 |

git stores the objects compressed by zlib, so a version of the data adds about 150 KiB to the repository. `ref/build/` is not in git. The tests need neither C nor the two source trees.

A case on which C crashes or hangs stops `make`. Such a case is left out of `src/case.rs` and listed below.

## The quirks

The quirks are kept in the port. The list is a note for the adaptation into `Canvas`.

### u8g2

1. **The coordinates are unsigned.** A coordinate below 0 wraps to a large number. `u8g2_DrawLine` has no intersection check, and a line with an end point below 0 runs the long way. The line from (-5, 10) to (20, 30) draws the row y = 30 from x = 20 to the right edge. The line from (-20, 32) to (100, 32) draws nothing.
2. **XOR draws a pixel twice as no pixel.** With draw colour 2, the pixels drawn twice disappear. The sections of the disc, the filled ellipse and the rounded box overlap on the axes and on the diagonals. The disc of radius 20 loses the whole horizontal and vertical axis: 1092 pixels instead of 1313. The circle of radius 20 loses 8 pixels. The quadrants of a mask share the pixels of the axes.
3. **A clip window replaces the clip window before.** `u8g2_SetClipWindow` does not intersect the new window with the old window.
4. **The draw colour and the clip window stay set from one page to the next.** A picture loop with a change of the colour sets the colour again at the start of each page. Without the colour set again, the case `box 0 0 80 64; color 0; disc 40 32 20 15` draws the box on the first page only, with pages of 1 or 3 tile rows.
5. **A radius larger than half of w or h wraps.** In `u8g2_DrawRBox` and `u8g2_DrawRFrame`, the lengths `ww` and `hh` wrap and pass the tests `>= 3`. Boxes and lines of about 65530 pixels follow. The rounded box of 10 x 10 pixels with radius 8 sets 1128 pixels, with the whole screen as one page.
6. **A line with a wrapped end loses the last row of the window.** In `u8g2_clip_intersection2`, a line whose end wraps past 0xffff gets the end `d - 1`, one pixel short of the window's edge. With pages, the window is the page, and each page loses the last row. When the line starts below the window, the line becomes a line from the top of the window to the wrapped end. For the two reasons, the frame of quirk 5 depends on the page height: 66 cases of rounded boxes and frames differ between the page heights.
7. **An ellipse with one radius 0 is 3 pixels.** `u8g2_DrawEllipse` with rx 0 and ry 3 sets the centre and the 2 tips, and with rx 3 and ry 0 the same. `u8g2_DrawFilledEllipse` with rx 3 and ry 0 sets the centre and the 2 tips. `u8g2_DrawFilledEllipse` with rx 0 and ry 3 draws the full vertical line of 7 pixels.
8. **A frame of height 0 is a line.** `u8g2_DrawFrame` with h 0 draws the top line of w pixels. The comment of the C says w = 0 and h = 0 do not work.
9. **An arc of radius 0 crashes.** `x * 255 / y` divides 0 by 0: SIGFPE in C, a panic in Rust. Left out of the cases.
10. **An ellipse of rx = ry = 0 hangs or overruns.** `u8g2_DrawEllipse` loops forever in C. The port panics on the overflow of `y`. `u8g2_DrawFilledEllipse` writes past the buffer: the assert of u8g2 aborts in C, the same assert panics in Rust. Left out of the cases.
11. **A clip window of width 0 overruns the buffer.** The window is 0 wide but not empty in the other direction, and a horizontal line crosses the window. `u8g2_clip_intersection2` returns the length 0, and the do/while loop of `u8g2_ll_hvline_vertical_top_lsb` runs past the buffer. The same holds for a window of height 0 and a vertical line. An inverted window (x0 > x1) gives a wrapped length and the same overrun. C aborts on the assert of u8g2, Rust panics. Left out of the cases. A window empty in both directions and a window outside the screen are safe and in the cases.
12. **The line skips the coordinate 0xffff.** `u8g2_DrawLine` lowers an end at x 0xffff by 1, against an endless loop.

### mui_2bpp

1. **The coordinates are signed.** `u8g2_DrawLine`, `u8g2_DrawCircle`, `u8g2_DrawDisc` and `u8g2_DrawBox` take the arguments as `int16_t`. A coordinate below 0 is below 0, and the line draws the visible part. A coordinate above 32767 is negative, the opposite of u8g2.
2. **No draw colour, no clip window.** A pixel keeps the larger of the old and the new level. Overlapping shapes merge and never cancel.
3. **The frames do not depend on the page height.** All 610 cases give the same frame at 8, 1 and 3 tile rows a page.
4. **The terms overflow from a radius of about 7700.** The terms of `u8g2_DrawCircle` and `u8g2_DrawDisc` are `int32_t`. The overflow is undefined in C. The port panics on the overflow, with the overflow checks of the test profile.
5. **A width above 32767 draws nothing.** `u8g2_DrawBox` takes w and h as `int16_t`.
