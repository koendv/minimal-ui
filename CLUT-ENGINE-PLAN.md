# A CLUT engine: a plan

A plan: drawing at 4 and 8 bits a pixel, for instruments with a menu and a graph on one screen. Rust is the main platform: `minimal-draw`, minimal-ui's menus and the primitives an instrument needs. LVGL, in C, an optional second consumer, for platforms with more RAM, flash and CPU. Both blend and anti-alias only by colour lookup table (CLUT) lookups. The CLUT is computed at build time. The plan replaces DRAW-PLAN.md. The plan does not depend on clut-dma: clut-dma is an accelerator, not a requirement.

## The decision

1. minimal-ui stays as the repository is now. The README is to be cleaned up. README.md is the author's.
2. Rust is the main platform. `minimal-draw` replaces DRAW-PLAN.md: minimal-ui's menus at 4 and 8 bpp, and the primitives an instrument needs.
3. LVGL is an optional second consumer, for platforms with more RAM, flash and CPU: a renderer for LVGL, in C. No alpha blending and no anti-aliasing by math at draw time, in either: only CLUT lookups.
4. clut-dma gets an 8 bpp mode without tiles (below, "clut-dma").

## The use case

Instruments: an oscilloscope, a vector network analyser, a spectrum analyser, a logic analyser. Part of the screen is a menu, part is a graph. Text lies over the graph.

## The setup

1. A pixel is a CLUT index of 8 or 4 bits ("8 bpp or 4 bpp").
2. An element writes indices, by an ink: a CLUT index, the full colour, anti-aliased or solid. An anti-aliased ink takes 3 consecutive indices, the full colour first: `base` for the coverage 1, `base + 1` for 2/3, `base + 2` for 1/3. A solid ink takes `base` alone, for the coverage 2/3 and 1: the pixels whose centre lies inside the shape. Coverage 0 is not drawn, nor a solid ink's 1/3. An element is the text, a trace, the grid, a cursor.
3. The CLUT holds the colours of the picture, the blends of each ink included. The blends are computed at build time: an ink blends towards the background of the element, a known colour.
4. Between inks the last write wins: an edge over another element blends towards the background, not towards the element below. Within an anti-aliased ink the higher coverage wins, the lower index: the segments of a trace overlap at each joint, and one segment's edge does not cut into the other's core. The test of the same ink by the index alone, `p - base < 3`: the ranges of two anti-aliased inks do not overlap, the application's to keep, not checked.
5. Removing an element means drawing the area again.
6. The order of the elements is the drawing order.
7. The anti-aliasing costs nothing at run time: the blends are entries of the CLUT.
8. A CLUT entry is 16 bits, in the display's format: RGB565 or RGB444. A CLUT of 256 entries takes 512 bytes; a CLUT of 16 entries, 32 bytes.
9. The wire carries RGB444 where the panel takes RGB444, by a register setting: 25 % less time than RGB565. DMA2D cannot produce RGB444; software expansion and clut-dma can.

## The first layout: a two-channel oscilloscope

| element | colours |
|---|---|
| background | 1 |
| grid | 1 |
| trace A, anti-aliased | 3 |
| trace B, anti-aliased | 3 |
| text, anti-aliased | 3 |
| trigger marker, cursor | 2 |
| total | 13 |

The drawing order, from back to front: the grid, trace B, trace A, the text. 13 colours fit a CLUT of 16 at 4 bpp for the graph alone; a menu on the same CLUT needs 8 bpp ("8 bpp or 4 bpp").

## Anti-aliasing

1. Text: 2 bits of coverage, 4 levels, as in minimal-ui and mui_2bpp. LVGL fonts in the A2 format give the coverage directly, and take half the flash of A4.
2. Lines: the coverage comes from the rasterizer, not from blending. The error accumulator of Wu's line algorithm gives the coverage as an integer. The blend comes from the CLUT.
3. Four levels for a line are coarse: on a nearly flat line the steps in intensity show a little. The compromise is the same as for 2-bit text.
4. Aliased or anti-aliased: the engine draws both, on request, with the same CLUT: aliased, a line one pixel a column and a glyph's coverage all or nothing, each coverage 0 or 3. The application decides when, such as aliased while updating and anti-aliased at rest. Measured on the scope scene of the first step: aliased drawing takes 77 % of the pixel writes of a frame, the traces 50 %; the expansion of 57600 pixels outweighs the drawing of 8506 writes. The Wu segments are half-open: the end point of a segment is the first step of the next, not drawn twice; 26 % fewer trace writes than with closed segments.

## Regions, proposed

One CLUT for the whole screen is the rule (Open 2); regions are the exception. A region is a rectangle of the screen with a CLUT of the region's own: the tile map of clut-dma at a coarse grain, a short list of rectangles instead of a map.

Two uses:

1. Other colours per region: each region has all 16 or 256 indices for the region's own purpose. Examples:
    - the menu: the inks of the text, the backgrounds (normal, focus, edit, disabled);
    - the graph: the colours of the oscilloscope;
    - the waterfall of a spectrum analyser: all 256 indices an intensity, a heat map of 256 levels;
    - the lanes of a logic analyser: a region per group of lanes, with colours of the group's own.
2. The same indices with another CLUT: a change of colour without a redraw. Examples:
    - a popup over the graph: a temporary region with a dimmed copy of the graph's CLUT, so the graph is not drawn again dimmed;
    - an alarm or a blink: a swap of the region's CLUT pointer, one write, as in the gauge demo of clut-dma;
    - a theme per region, light or dark.

The rules:

1. The regions are rectangles without overlap, together covering the screen; few, 2 to 8. A popup splits the region below into up to 4 rectangles while the popup is open.
2. The CLUTs are made at build time.
3. The CLUT pointer of a region can change at run time.
4. A popup is a temporary region with a CLUT of the popup's own.
5. A widget stays inside one region.

The costs:

1. The draw unit clips each draw call to the regions the call crosses, and looks up the ink per region: per draw call, not per pixel.
2. A widget across a region border would need an ink in every region covered: rule 5 avoids the case. The PC simulation reports a missing ink.
3. The send is one display window per region. LVGL's flush areas are split at the region borders. In software the expansion takes the region's CLUT; with clut-dma each request names the region's CLUT; with DMA2D the CLUT is loaded again per region, up to 1024 bytes, not during a transfer.
4. The CLUTs are in flash: 512 bytes at 8 bpp, 32 bytes at 4 bpp, per region and per theme.
5. Closing a popup: the popup overwrote the pixels below. The area below is drawn again.

## LVGL

1. The engine is an LVGL draw unit. LVGL has a table of draw callbacks per task type, NULL for the types a unit does not draw (`lv_draw_unit_draw_cbs_t`, `src/draw/lv_draw_private.h`). No fork of LVGL.
2. The engine draws: fill, border, line, letter and label, and images already in the pixel format. LVGL's software renderer is switched off.
3. An LVGL colour maps to an ink: a CLUT index, anti-aliased (3 consecutive indices) or solid (1), from a table made at build time. The draw unit looks up the ink once per draw call.
4. Left out, as the features need math or a colour per pixel: shadows, gradients, blur, free transparency, transforms. Free transparency: an opacity of LVGL other than 0 or 255 (`opa`, `bg_opa`, `text_opa`, layers with opacity); transparency only as entries of a CLUT, fixed at build time. A line is anti-aliased where the ink is anti-aliased, as a trace in the graph; solid elsewhere. A rounded corner can be a coverage table in flash, as a glyph. Exports of SquareLine Studio and EEZ Studio do not work as exported: a theme without shadows, gradients and free transparency, and a check reporting what breaks.
5. An indexed image is taken directly (`use_indexed`): LVGL then makes no ARGB8888 copy (`src/image/lv_bin_decoder.c`, line 431).
6. The graph belongs to the application. The application writes the traces straight into the frame, at the application's own rate. LVGL draws the menus beside the graph. A pixel holds one index: where LVGL draws over the graph, such as text over the traces, the traces under the text are drawn again. In the full-frame mode: LVGL draws straight into the I8 frame (direct render mode). One context writes the frame: the trace writes and LVGL's rendering never run at the same time. In partial mode the traces are drawn inside LVGL's render, into each strip: one owner of the send, one writer.
7. Two modes. A full frame in RAM, for a graph owned by the application: 57600 bytes at 240 × 240, the reference panel of the plan; 67200 at 240 × 280, 76800 at 320 × 240; the STM32G0B1 (144 KiB of RAM), the ESP32-C3 and the RP2040 fit. Partial rendering, without a frame owned by the application: strips of I8, 5760 bytes for 24 rows of 240 × 240, 11520 bytes for two in ping-pong; the graph area rendered again on a change of a trace (Partial rendering, below). LVGL needs at least 32 KiB of RAM and 128 KiB of flash (LVGL's README): in partial mode, LVGL's own needs set the floor.

### LVGL's size, measured

LVGL at commit `44d463822`, built for the Cortex-M0+ with arm-none-eabi-gcc 14.2.1, `-Os`, unused sections removed; a screen of 240 × 240 with a label, a button, a chart of two series of 120 points and a scale; the default theme, flex, Montserrat 14; the widgets label, button, chart, scale, line and image (the scale needs line and image); no logging, no asserts. The heap measured on the PC in 32 bits, after 10 refreshes. A build without a board: the HAL and the application not counted, the stack not measured.

| | flash | heap, most used | draw buffer |
|---|---|---|---|
| LVGL with the software renderer, RGB565 | 187392 bytes | 7772 bytes | 11520 bytes, a tenth of the screen |
| LVGL without a renderer, the base of the engine | 101416 bytes | 7428 bytes | the engine's strips |
| LVGL with every widget of the template, the software renderer | 241816 bytes | | |
| minimal-ui, the demo on the STM32G0B1, the whole firmware | 36384 bytes | 2291 bytes of RAM in all | |

1. The flash with the software renderer: the renderer 79730 bytes, the core 28371, the widgets 17244, misc 14993, Montserrat 14 13649, the draw layer 11193, the rest about 22000.
2. The engine replaces the 79730 bytes of the renderer: LVGL's base of about 100 KiB plus the engine's own code.
3. LVGL's cost is the flash more than the RAM: about 8 KiB of heap for the screen above, against the 32 KiB of LVGL's README. The heap grows with the objects of a screen; a menu of many items not measured.
4. The STM32G0B1 (512 KiB of flash) holds LVGL with room. Parts with 64 KiB of flash, such as the PY32F030 and the CH32V203C8, do not.

### LVGL and the engine, measured on the Cortex-M0+

The scope scene, 240 × 240, in both: a grid, two traces of 241 points, a cursor, four texts in Montserrat 14 (LVGL in 4 bits, the engine the same glyphs in 2 bits). LVGL 9: a chart over the screen, a line, four labels; RGB565, partial mode, a buffer of 24 rows. The engine in C: four layers of 2 bits. The Nucleo-G0B1RE at 64 MHz, flash at 2 wait states, times by TIM2; the send left out of both. `clut-engine-proto/g0b1/`: `build.sh arm`, `run.sh`, `show.py`. The frames of the engine on the board equal the frames on the PC, by checksum; the strips equal the whole frame, an update equals a frame drawn anew.

| -Os | LVGL 9 | engine, strips of 24 rows | engine, a whole frame |
|---|---|---|---|
| a frame | 174.9 ms | 39.6 ms: 27.8 ms drawn, 11.8 ms the expansion | 14.2 ms |
| an update of the traces | 174.8 ms | 39.6 ms | 11.4 ms |
| the expansion to RGB565 in software | none | in the 39.6 ms | 11.8 ms, 9.1 ms with the CLUT in RAM; none with clut-dma |
| flash, code | 110 KB | about 3 KB, the circle, the disc, the arc and the rounded box included | the same |
| flash, font | 14.4 KB | 2.5 KB | the same |
| RAM | 48 KiB heap (22.5 KB peak), 11.5 KB buffer, 3.4 KB stack | 5.8 KB strip, 1 KB of rows, 0.3 KB stack | 57.6 KB frame, 1 KB of rows, 0.3 KB stack |

At -O2: LVGL 163.9 ms; the engine 10.5 ms a frame, 8.9 ms an update; LVGL's flash 155 KB, the engine's 11 KB. Both builds hold 3.9 KB of samples, not counted above.

1. Strips: 4.4 times faster than LVGL, the expansion included; 7 KB of RAM against 38 KB; 3 KB of code against 110 KB.
2. A whole frame: 15 times faster for an update with clut-dma, 7.5 times with the expansion in software. The grid stays: an update clears two layers and draws the traces and their labels again. The cost: 57.6 KB of RAM against about 38 KB for LVGL at the heap's peak.
3. In strips the expansion is 30 % of the time, at 12 to 16 cycles a pixel from a CLUT in flash: the case for clut-dma, or for the whole frame.
4. The engine as measured: no 64-bit operation (the Cortex-M0+ has no division and no 64-bit multiply; the gradient by 16 steps of a shift and a subtraction); the grid and the cursor as spans, no Wu; the clearing a word at a time (newlib-nano's memset goes a byte at a time).
5. LVGL as configured: the widgets and the formats trimmed; profiled and tried with other settings below. LVGL's lines have whole-pixel ends: the chart's points are integers.
6. Times move by about 10 % with the placement of the code in flash.

LVGL profiled on the board: SysTick every 100 µs takes the interrupted PC, `prof.sh`; and timed with other settings, `variants.sh`.

| LVGL, -Os | buffer of 24 rows, 11.5 KB | 80 rows, 38.4 KB | 120 rows, 57.6 KB |
|---|---|---|---|
| 241 points: the chart crowded, a vertical span per x, no anti-aliasing | 174.9 ms | 64.8 ms | 50.4 ms |
| 239 points: a polyline, anti-aliased as the engine | 260.7 ms | 163.4 ms | 150.6 ms |

7. Crowded, at 24 rows: 30 % of the time in 64-bit arithmetic in software, `__divdi3`, `__muldi3`, `ldivmod`. The chart maps each value to y with a 64-bit division (`value_to_y_unclamped`), for each point of each series in each strip: 10 × 2 × 241 divisions a frame. A larger buffer means fewer strips: 175 ms at 24 rows, 50 ms at 120.
8. The polyline, at 120 rows: 65 % in the anti-aliased lines by masks: `lv_draw_mask_line` 18 %, the blending to RGB565 16 %, `lv_memset` of the masks 10 %, `lv_draw_sw_line` 6 %, the divisions 10 %.
9. Against the engine, anti-aliased both: in strips, 260.7 ms against 39.6 ms, 6.6 times, at 26 KB of RAM (10.8 KB heap at the peak, 11.5 KB buffer, 3.4 KB stack) against 7 KB; with 57.6 KB, 150.6 ms against an update of 11.4 ms, 13 times with clut-dma, 6.5 times with the expansion in software.
10. LVGL's fastest setting, crowded at 120 rows, 50.4 ms, draws the traces without anti-aliasing: the engine's strips take 39.6 ms, anti-aliased, in 7 KB of RAM against 83 KB.

### Frames a second with the send, measured

The send by DMA added, RGB565 in both, the traces new in each frame, 20 frames timed. The Nucleo-G0B1RE: SPI1 at 32 MHz on the pins of `boards/stm32g0`, the registers by hand (`g0b1/send_g0.c`, `fps.sh`). The Sunton ESP32-2424S012: the ESP32-C3 at 160 MHz, ESP-IDF 5.5.5 at -Os, SPI2 at 40 MHz on the GC9A01 by `esp_lcd` (`esp32c3/`, `read.py`), the frame on the panel. LVGL with two buffers, the flush starting the DMA, the flush-wait callback waiting. The engine in strips: each strip drawn, expanded into one of two RGB565 strips, sent while the next is drawn. The engine with a frame kept: the traces updated, the frame expanded 4 rows at a time into two small buffers, each sent while the next is expanded.

| a frame, frames a second | Nucleo, 64 MHz, SPI 32 MHz | Sunton, 160 MHz, SPI 40 MHz |
|---|---|---|
| the send alone | 28.3 ms, 35.3 | 23.5 ms, 42.6 |
| engine, strips of 24 rows | 39.4 ms, 25.4 | 24.3 ms, 41.2 |
| engine, a frame kept | 39.8 ms, 25.1 | 27.7 ms, 36.1 |
| RGB444, the send alone | 21.3 ms, 47.0 | 17.7 ms, 56.5 |
| engine in RGB444, strips of 24 rows | 41.2 ms, 24.2 | 18.5 ms, 54.0 |
| engine in RGB444, a frame kept | 32.9 ms, 30.4 | 22.2 ms, 45.2 |
| LVGL, 2 × 24 rows, crowded | 177.8 ms, 5.6 | 62.5 ms, 16.0 |
| LVGL, 2 × 24 rows, polyline | 262.3 ms, 3.8 | 85.2 ms, 11.7 |
| LVGL, 2 × 80 rows, crowded | 73.7 ms, 13.6 | 32.9 ms, 30.4 |
| LVGL, 2 × 80 rows, polyline | 170.9 ms, 5.9 | 54.8 ms, 18.3 |
| LVGL's code in IRAM, 2 × 24 rows, crowded | | 37.4 ms, 26.8 |
| LVGL's code in IRAM, 2 × 24 rows, polyline | | 56.3 ms, 17.8 |
| LVGL's code in IRAM, 2 × 80 rows, crowded | | 28.2 ms, 35.5 |
| LVGL's code in IRAM, 2 × 80 rows, polyline | | 43.0 ms, 23.3 |

The RAM of the send: the engine's strips 5.8 KB and 2 × 11.5 KB; a frame kept 57.6 KB and 2 × 1.9 KB; LVGL 2 × 11.5 KB or 2 × 38.4 KB, and the heap, 10.8 to 22.5 KB at the peak. Drawing alone on the Sunton, the send left out: the engine 3.4 ms a frame, 2.9 ms an update; LVGL 55.4 ms crowded and 77.9 ms as a polyline at 24 rows.

11. Anti-aliased both, LVGL as a polyline: the engine at 6.7 times LVGL's frames a second on the Nucleo, at 24 rows; 4.3 times against two buffers of 80 rows. On the Sunton, LVGL's code from the flash cache: 3.5 and 2.3 times; LVGL's code in IRAM: 2.3 and 1.8 times.
12. On the Sunton the engine in strips comes within 4 % of the send alone: the send sets the frame rate. On the Nucleo the drawing, 27.8 ms, and the expansion, 11.8 ms, exceed the send: clut-dma takes the expansion away.
13. A frame kept: the update and the send in turn, as a frame changed while sent tears. Strips overlap the drawing with the send and come out faster here; a frame kept wins where little changes.
14. LVGL comes closest crowded at 80 rows on the Sunton: 30.4 frames a second, 35.5 with LVGL's code in IRAM, against the engine's 41.2. The traces without anti-aliasing, 77 KB of buffers.
15. The byte order of RGB565: on the Nucleo SPI1 in 16-bit frames, RGB565 as in memory. On the Sunton the SPI goes a byte at a time: LVGL draws RGB565 with the bytes swapped, 1 to 2 ms a frame faster than a swap in the flush; the engine's CLUT holds the bytes swapped, at no cost.
16. The send alone: on the Nucleo 28.3 ms against 28.8 ms computed for 115200 bytes at 32 MHz, the gap of 1.5 % not explained; on the Sunton 23.5 ms against 23.0 ms, the window commands of each strip.
17. RGB444, the engine only, LVGL drawing no RGB444: two pixels in 3 bytes, COLMOD 0x03, the CLUT in RGB444, 4 pixels packed into 3 halfwords. A quarter less on the wire: where the send sets the rate, 22 to 31 % more frames a second, the Sunton's strips at 54.0 and a frame kept on the Nucleo at 30.4. The Nucleo's strips stay at the drawing's rate. Anti-aliased both, the engine in RGB444 on the Sunton: 4.6 times LVGL's polyline at 24 rows, 3.0 times at 80 rows; LVGL's code in IRAM, 3.0 and 2.3 times.
18. On the Sunton two buffers of 120 rows do not fit the heap: the second `malloc` fails, and LVGL draws with one buffer, without a warning.

The limits of the comparison:

19. LVGL does more each frame: an object tree, styles, layout, invalidation, the mapping of the values to y. The engine draws one scene from samples already in screen coordinates.
20. The engine tuned on the scene: the division, the clearing, the window in registers, the loops, the grid as spans. LVGL as shipped: the 64-bit division of `value_to_y_unclamped` left as is.
21. The quality differs: the engine 4 levels of coverage; LVGL 16 for the text, a font of 4 bits, and 256 for the lines. The engine's traces at 33 dB against full precision, LVGL's not measured. LVGL's chart points on whole pixels.
22. The flash not like for like: the engine's 3 KB draws only, no widgets, events, input, layout, kerning or UTF-8. The counterpart: the engine with minimal-ui's menus; minimal-ui's firmware today 36 KB. Montserrat 14 holds 158 glyphs, 95 ASCII and 63 symbols: the ASCII bitmaps 3.5 KB of 8.8 KB. An ASCII font of LVGL: about 6 KB, estimated, against the engine's 2.5 KB.
23. The scope is LVGL's worst case: dense traces meet the division per point and the lines by masks. A menu, mostly text, tests the engine where LVGL is strongest.
24. On the Sunton LVGL's code ran from the flash cache: `LV_ATTRIBUTE_FAST_MEM` not in IRAM, 110 KB of code against a cache of 16 KB, the flash in DIO at 80 MHz. Measured: all of LVGL's code in IRAM, a diagnosis by a linker fragment (`esp32c3/components/lvgl/iram.lf`), the font left in flash. The scope 15 to 40 % faster, the menu drawn alone 4 times faster. The cost: 127 KB of the C3's 321 KB of RAM. LVGL's usual port, the marked functions alone in IRAM: points 31 to 34. The engine's figures the same in both images, 24.26 ms against 24.27. The figures with the code in IRAM: an upper bound for LVGL, not a setting for the target, a small MCU with little RAM. The figures for the target: the Nucleo's, and the Sunton's with the code in flash.
25. The figures with clut-dma: the times without the expansion, a projection, not a measurement of the hardware.

### The menu, measured

The second scene, where LVGL is strongest: 7 rows of 32 pixels, a label and a value in each, Montserrat 14; the focus a box with rounded corners, radius 6; one row disabled. The engine: the labels in layer 3, the values in layer 1, the disabled row in layer 2, the focus in layer 0; the menu's own CLUT. LVGL: a plain object for the focus, radius 6, the background alone; 14 labels. The same colours; the two frames side by side on the PC alike. The update: the focus one row down, to the last, and back. LVGL redraws the two areas of the focus, 13920 pixels; the engine the band of the two rows, 62 rows, 14880 pixels. The engine's box with rounded corners now by spans, equal to the box pixel by pixel for radii 0 to 12. The engine's move in a frame kept checked against the frame drawn anew, the strips against the whole: equal.

Drawing alone, the engine's figures with the expansion to RGB565, as LVGL's:

| drawing alone | Nucleo | Sunton |
|---|---|---|
| engine, a whole frame in strips | 22.7 ms | 6.1 ms |
| engine, a move in strips | 8.0 ms | 2.1 ms |
| engine, a move in the frame kept, expansion included | 5.3 ms | 1.5 ms |
| LVGL, 24 rows, a whole frame | 37.3 ms | 39.1 ms; code in IRAM 9.2 ms |
| LVGL, 24 rows, a move | 12.0 ms | 11.5 ms; code in IRAM 3.0 ms |
| LVGL, 80 rows, a whole frame | 22.4 ms | 23.7 ms; code in IRAM 5.5 ms |
| LVGL, 80 rows, a move | 8.6 ms | 8.7 ms; code in IRAM 2.1 ms |

With the send, RGB565:

| with the send, frames a second | Nucleo | Sunton |
|---|---|---|
| the send alone, a whole frame | 28.2 ms, 35.5 | 23.5 ms, 42.6 |
| engine, a whole frame in strips | 29.2 ms, 34.2 | 24.3 ms, 41.2 |
| engine, a move in strips | 9.3 ms, 107 | 6.3 ms, 158 |
| engine, a move in the frame kept | 10.0 ms, 100 | 7.1 ms, 140 |
| LVGL, 2 × 24 rows, a whole frame | 41.6 ms, 24.0 | 44.6 ms, 22.4 |
| LVGL, 2 × 24 rows, a move | 14.5 ms, 69 | 14.4 ms, 69 |
| LVGL, 2 × 80 rows, a whole frame | 35.9 ms, 27.9 | 34.8 ms, 28.8 |
| LVGL, 2 × 80 rows, a move | 12.0 ms, 83 | 12.0 ms, 83 |
| LVGL's code in IRAM, 2 × 24 rows, a whole frame | | 25.3 ms, 39.5 |
| LVGL's code in IRAM, 2 × 24 rows, a move | | 7.6 ms, 132 |
| LVGL's code in IRAM, 2 × 80 rows, a whole frame | | 25.7 ms, 38.9 |
| LVGL's code in IRAM, 2 × 80 rows, a move | | 6.8 ms, 147 |

26. The Nucleo: the engine draws the menu 1.6 times faster than LVGL at 24 rows, equal at 80 rows for a whole frame, 1.1 times for a move. With the send 1.2 to 1.6 times LVGL's frames a second; the engine at the send's limit, 29.2 ms against 28.2.
27. The Sunton, LVGL's code in IRAM: a tie. Both at the send's limit; drawn alone, LVGL at 80 rows faster than the engine in strips, 5.5 ms against 6.1, a move equal, 2.1 ms. LVGL's code from the flash cache: the engine 1.2 to 2.3 times faster, the flash cache LVGL's limit.
28. For menus speed is not the engine's argument; the flash is. The Nucleo's images, the board's start-up and the send included: the engine 6.3 KB, LVGL 124.7 KB.
29. The RAM about equal for the menu at 24 rows. The engine in strips: a strip of 5760 bytes, two buffers of 24 rows in RGB565, 23040 bytes, the stack 288 bytes: 29 KB. Buffers of 4 rows, as the frame kept uses, would bring the engine to 10 KB, not measured. LVGL: two buffers of 23040 bytes, the heap's peak 7052 bytes, the other variables 2.7 KB, the stack 3288 bytes: 36 KB. The bench's `.bss` counts neither: the engine's holds a whole frame of 57600 bytes, LVGL's a heap of 47160 bytes.
30. The engine's text plots pixel by pixel, each with a test of the window; LVGL copies glyphs by rows. The engine's whole frame, drawn alone, 10.4 ms on the Nucleo: room left in the text.

### Code in RAM, measured

The engine small enough to run from RAM on a small MCU; LVGL not. On the Nucleo the engine's object linked into `.data`, copied at start-up (`g0b1/ram.sh`); the flash at 2 wait states, the prefetch and the instruction cache on. On the Sunton the engine's code in IRAM by a linker fragment (`esp32c3/main/iram.lf`), and LVGL's usual port: the functions marked `LV_ATTRIBUTE_FAST_MEM` in IRAM (`esp32c3/conf/lv_fast_iram.h`).

| the Nucleo, the engine | code in flash | code in RAM | code and constants in RAM |
|---|---|---|---|
| RAM for the code | 0 | 2.4 KB | 9.6 KB |
| the scope, strips drawn and expanded | 39.6 ms | 33.8 ms | 33.1 ms |
| the expansion of a frame to RGB565 | 11.8 ms | 8.7 ms | 8.4 ms |
| the scope, strips sent | 40.2 ms, 24.9 | 34.2 ms, 29.2 | 33.7 ms, 29.6 |
| the scope in RGB444, strips sent | 41.2 ms, 24.2 | 36.4 ms, 27.5 | 35.9 ms, 27.9 |
| the menu, strips drawn and expanded | 22.7 ms | 18.9 ms | 18.7 ms |
| the menu, a move in strips sent | 9.3 ms, 107 | 8.5 ms, 117 | 8.6 ms, 116 |
| the menu, a whole frame sent | 29.2 ms, 34.2 | 28.8 ms, 34.8 | 28.9 ms, 34.7 |

| the Sunton | code in flash | marked functions in IRAM | all of LVGL's code in IRAM |
|---|---|---|---|
| RAM for LVGL's code | 0 | 15.2 KB | 127 KB |
| the menu drawn, 24 rows | 39.1 ms | 33.0 ms | 9.2 ms |
| the menu drawn, 80 rows | 23.7 ms | 19.9 ms | 5.5 ms |
| the menu, 2 × 24 rows sent | 44.6 ms, 22.4 | 38.9 ms, 25.7 | 25.3 ms, 39.5 |
| the menu, 2 × 80 rows sent | 34.8 ms, 28.8 | 32.0 ms, 31.3 | 25.7 ms, 38.9 |
| the scope, 2 × 24 rows, polyline, sent | 85.2 ms, 11.7 | 79.7 ms, 12.6 | 56.3 ms, 17.8 |
| the scope, 2 × 80 rows, polyline, sent | 54.8 ms, 18.3 | 53.1 ms, 18.8 | 43.0 ms, 23.3 |

31. The Nucleo: the engine's code in RAM, 2.4 KB, makes the scope 15 % faster, 29.2 frames a second against 24.9; the expansion gains most, 26 %. The constants in RAM as well add 1 to 2 %, for 7 KB more: not worth the RAM. The menu at the send's limit already: a move 8 % faster, a whole frame the same.
32. The Sunton: the engine's code in IRAM, drawing alone, 8 % faster, 5.6 ms against 6.1 for the menu; with the send no change, the send the limit.
33. LVGL's usual port: 15.2 KB of IRAM, the menu 8 to 16 % faster, the scope 2 to 7 %. The flash cache's cost lies mostly outside the marked functions: in the object tree, the labels, the refresh. Only all of the code in IRAM, 127 KB, removes the cost.
34. LVGL's usual port against the engine, the Sunton, with the send: the menu 1.3 to 1.6 times the engine's time for a whole frame, 1.7 to 2.1 times for a move; the scope as a polyline 2.2 to 3.3 times.

### The thick ring and the dial, measured

A thick anti-aliased ring, for a dial: `primitives/`, in Rust only, the C version dropped. `src/ring.rs`, `src/wu_ring.rs` and `src/dial.rs` in the crate primitives, `bench/nucleo/` the Nucleo, `bench/sunton/` the dial on the Sunton. Coverage at 3 levels: 0, 1/3, 2/3, 1. The pixel: a colour pair in the high nibble, the level in the low. Two algorithms:

- `Ring`, after Vadillo: per row the squared distance DX² + DY² against the thresholds of the outer and the inner edge, walked from row to row. One division per edge at setup.
- `WuRing`: two Wu circles, at the outer and at the inner radius. The outer circle gives the outer edge's coverage, the inner circle the inner edge's, a full run between. Rows from the centre upward, the bounds moved by additions, each row written above and below the centre. No multiplication per pixel.

The Nucleo-G0B1RE at 64 MHz, code in flash, a frame buffer of 240 × 240, cycles by TIM2 (`bench/nucleo/run_wu.sh`). The frames on the board equal the frames on the PC, by checksum.

| the ring, opt-level 3 | pixels lit | `Ring`, cycles | `WuRing`, cycles | `WuRing` / `Ring` | pixels that differ |
|---|---|---|---|---|---|
| r 10, w 2 | 164 | 40300 | 12093 | 0.30 | 4 |
| r 40, w 5 | 1412 | 97818 | 44806 | 0.46 | 40 |
| r 100, w 12 | 7968 | 230562, 3.60 ms | 128069, 2.00 ms | 0.56 | 80 |
| a disc, r 30 | 11441 | 114803 | 68641 | 0.60 | 16 |

`WuRing::draw`: 1.6 KB of code at opt-level s, 2.2 KB at opt-level 3; the stack 432 to 460 bytes. At opt-level s the ratio 0.26 to 0.56.

The dial on the Sunton ESP32-2424S012 (`bench/sunton/`). The ring: outer radius 120, width 16, the centre on a pixel corner. The arc from 135° clockwise to the finger, a range of 270°. The ring drawn once by `WuRing` into a frame buffer of 57600 bytes. A change rewrites the pair nibbles in boxes of at most 15° between the old end and the new, expands the boxes through the CLUT to RGB565 and sends each box in a window. The moving end radial, anti-aliased by the distance along the axis to the end's half plane: no square root. The ESP32-C3 at 160 MHz, SPI2 at 40 MHz by DMA, RGB565; the CST816D on I2C at 100 kHz, the report interval set to 10 ms. Code in flash. On the PC, the boxes of every change painted equal the whole screen painted, for drags, jumps, both ends and touches anywhere.

At start: the ring drawn 0.87 ms, the pairs of the whole screen painted 3.5 ms, the whole screen sent 23.6 ms.

| without a finger, console keys | per update, mean (max) | pixels sent, mean |
|---|---|---|
| slow drag, 2° steps | 0.28 ms (0.83) | 293 |
| fast drag, 12° steps | 0.68 ms (0.81) | 877 |
| 100 values, 2.7° steps | 0.34 ms (0.43) | 375 |
| a jump across 270° | 13.1 ms (14.8) | 19623 |

| with a finger, 2811 reports | median | 95 % | max |
|---|---|---|---|
| the gap since the previous report | 13 ms | 16 ms | 30 ms |
| the touch read, I2C at 100 kHz | 0.92 ms | 0.94 ms | 1.05 ms |
| the angle, an integer atan2 | 25 µs | 30 µs | 76 µs |
| the pair nibbles rewritten | 95 µs | 207 µs | 4.8 ms |
| expanded and sent | 253 µs | 495 µs | 10.2 ms |
| pixels sent | 231 | 702 | 19623 |
| a report in all, the read included | 1.3 ms | 1.7 ms | 15.9 ms |

35. `WuRing` draws a ring in 0.30 to 0.60 of `Ring`'s time, the gain largest on small rings. The two differ by at most one level. Against the exact area of the annulus, `WuRing`'s worst error is half of `Ring`'s, the mean error about equal.
36. A drag step on the Sunton: about 0.3 to 0.7 ms. The touch read costs more than the drawing. The touch controller reports every 12 to 16 ms, 13 ms in 83 % of the reports: the report interval sets the reaction time, not the drawing.
37. The large maxima are taps elsewhere on the ring: a jump of up to 19623 pixels, 15 ms, the send 10 ms of it. A jump shows at most one report late.
38. The frame buffer of 57600 bytes fits the ESP32-C3 and the STM32G0B1, not the small parts. For a dial of 16 to 32 settings, the author's alternative: one CLUT entry per segment, gaps between the segments; a step sets CLUT entries and sends the boxes of the segments changed; the frame constant, in flash. Not built.
39. The ring and the dial are in Rust; Agreed 3 names C for the engine.

### The thick line, measured

A thick anti-aliased line, in Rust: `primitives/src/line.rs`. The rectangle around the segment, `w` pixels wide across the line, the ends flat. Four half planes in doubled coordinates: the two sides, `w·L ± cross(u, p)`, and the two ends, `dot(u, p)` and `L² - dot(u, p)`, with `u` the segment and `L` the length, one integer square root at setup. A pixel's level that of the smallest edge value, at 3 levels, by the distance along the axis, as the dial's ends. No multiply or division per pixel. Two ways to visit the pixels, the same levels:

- by rows: per edge and per threshold a bound, moved from row to row by an exact incremental division, one division per bound at setup; the full part of a row a fill, the edge pixels one by one;
- Murphy's walk (IBM Technical Disclosure Bulletin 20(12), 1978): a Bresenham base line, one pixel longer at each end, and at each base pixel a Bresenham line across, the two in phase; each pixel by itself. Three changes against the paper were needed for the anti-aliased band: the across lines turned as Murphy's own table turns them, each side of an across line stopped on that side's own edge, and the slope taken from the exact segment, not from the rounded end pixels.

On the PC, 3025 lines (random, short, off the screen, axis-parallel, diagonal; widths 1 to 16; ends on pixel centres and on corners): both equal the per-pixel levels exactly, no pixel missing. Against the exact area of the rectangle, 16 × 16 samples a pixel: the mean error 0.07 levels, the worst 1.25.

A line of 100 pixels from the centre of a frame buffer of 240 × 240, code in flash. The Nucleo-G0B1RE at 64 MHz, Rust at opt-level 3, cycles by TIM2 (`bench/nucleo/run_line.sh`); the Sunton ESP32-C3 at 160 MHz, each line drawn 50 times (`bench/sunton/`, key `l`). On both boards the two frames equal.

| angle | width | Nucleo, rows | Nucleo, Murphy | Sunton, rows | Sunton, Murphy |
|---|---|---|---|---|---|
| 0° | 2 | 0.41 ms | 1.39 ms | 58 µs | 249 µs |
| 0° | 8 | 0.49 ms | 2.72 ms | 66 µs | 475 µs |
| 0° | 16 | 0.60 ms | 4.50 ms | 85 µs | 780 µs |
| 30° | 2 | 0.72 ms | 1.50 ms | 122 µs | 261 µs |
| 30° | 8 | 0.81 ms | 2.98 ms | 161 µs | 518 µs |
| 30° | 16 | 0.94 ms | 4.94 ms | 169 µs | 858 µs |
| 45° | 2 | 0.61 ms | 1.57 ms | 123 µs | 275 µs |
| 45° | 8 | 0.69 ms | 3.12 ms | 161 µs | 544 µs |
| 45° | 16 | 1.15 ms | 5.36 ms | 206 µs | 936 µs |
| 70° | 2 | 1.07 ms | 1.29 ms | 187 µs | 232 µs |
| 70° | 8 | 1.15 ms | 2.65 ms | 227 µs | 453 µs |
| 70° | 16 | 1.28 ms | 4.46 ms | 264 µs | 750 µs |

The code of both: 2.2 KB at opt-level s, 3.8 KB at opt-level 3; the stack 680 bytes. At opt-level s on the Nucleo, Murphy's walk 1.1 to 7.0 times the time of the rows. The lit pixels at 30°: 259, 862 and 1666 for the widths 2, 8 and 16. On the Sunton a fan of 24 lines, 88 pixels long, widths 1 to 12, by rows: 3.5 ms.

40. By rows the line is 1.2 to 9.2 times faster than Murphy's walk; the gain largest on wide, flat lines, where a row's inside is one fill.
41. Murphy's walk comes close only on thin, steep lines: 1.2 times at 70°, width 2. There the rows pay a cost per row, eight bounds advanced, about 300 cycles a row on the Sunton, and a steep line has a row per pixel of length. To lower, if thin needles matter: advance only the bounds a row needs.
42. A needle of 100 pixels on the Sunton: 0.06 to 0.26 ms, well inside a touch report of 13 ms.

The rows as runs. In a row each edge is linear in x, so the pixels where the smallest edge value reaches a threshold form one interval, and the intervals of the three thresholds are nested: a row is runs of the levels 1, 2, 3, 2, 1, never a pixel by itself. The bounds of the third threshold added, 12 bounds a row instead of 8; the left and right edge of each pair of opposite edges fixed at setup; 8 divisions at setup instead of 12; an edge run keeps the higher level, the full run a fill. The same frames: the PC tests exact against the per-pixel levels, a test of lines over each other added (crossings, polylines); the checksum of the Nucleo's frames unchanged, 2cb12d7b. Murphy's walk kept as a reference, not for production code.

| angle | width | Nucleo, opt-level s | Nucleo, opt-level 3 | Sunton, opt-level s | Sunton, opt-level 3 |
|---|---|---|---|---|---|
| 0° | 2 | 32784 → 8279 | 26079 → 6184 | 120 → 33 µs | 58 → 30 µs |
| 0° | 8 | 39336 → 13217 | 31227 → 10312 | 140 → 46 µs | 66 → 37 µs |
| 0° | 16 | 48072 → 19801 | 38091 → 15816 | 173 → 68 µs | 85 → 53 µs |
| 30° | 2 | 67583 → 51546 | 46604 → 38602 | 230 → 154 µs | 122 → 137 µs |
| 30° | 8 | 76962 → 61137 | 51963 → 44082 | 287 → 203 µs | 161 → 182 µs |
| 30° | 16 | 86685 → 68090 | 59811 → 51265 | 300 → 211 µs | 169 → 190 µs |
| 45° | 2 | 63543 → 62348 | 38325 → 41630 | 217 → 192 µs | 123 → 150 µs |
| 45° | 8 | 72636 → 71294 | 43732 → 46894 | 271 → 238 µs | 161 → 192 µs |
| 45° | 16 | 105981 → 82154 | 73322 → 61056 | 368 → 258 µs | 206 → 213 µs |
| 70° | 2 | 104196 → 86904 | 67863 → 62312 | 352 → 257 µs | 187 → 223 µs |
| 70° | 8 | 113381 → 96030 | 73159 → 67450 | 408 → 304 µs | 226 → 268 µs |
| 70° | 16 | 125401 → 106868 | 81020 → 74960 | 461 → 347 µs | 264 → 311 µs |

The Nucleo in cycles, the line's setup included; the Sunton per line, the setup not included.

43. A flat line 2 to 4 times faster: its rows are long runs, before mostly edge pixels one by one.
44. At opt-level s, the boards' setting, faster in every case, by 1.02 to 4.0 times.
45. At opt-level 3 on the Sunton a steep line 12 to 22 % slower, on the Nucleo 45° at width 2 8 % slower: a steep line has a row per pixel of length, and the cost per row, 12 bounds against 8, outweighs the pixels saved. To lower: the rows split at the rectangle's corners, two edges a row between them instead of four; the bounds of the other two thresholds from the first by a carry, in registers; a steep line by columns, fewer lines to scan.

By columns. The same scan with x and y swapped: a column's runs, every stride-th byte, the full run a loop, not a memset. `Line::cols`, for a frame or a region drawn in columns, not a row strip; `Line::draw`, by columns where |dy| > |dx|, else by rows: the fewer scan lines. One generic scan for both; the slice of a row taken once a row. The same frames: the PC tests exact for rows, columns and `draw`, alone and over each other, on a frame of 96 × 80; on both boards the three frames equal, the Nucleo's checksum unchanged.

| angle | width | Nucleo s, rows | Nucleo s, cols | Nucleo 3, rows | Nucleo 3, cols | Sunton s, rows | Sunton s, cols | Sunton 3, rows | Sunton 3, cols |
|---|---|---|---|---|---|---|---|---|---|
| 0° | 2 | 8276 | 72188 | 6219 | 52124 | 35 µs | 246 µs | 29 µs | 193 µs |
| 30° | 2 | 50643 | 82036 | 38150 | 58128 | 158 µs | 252 µs | 136 µs | 225 µs |
| 45° | 2 | 61483 | 62579 | 41052 | 44883 | 196 µs | 193 µs | 146 µs | 153 µs |
| 45° | 16 | 80788 | 95563 | 60050 | 87011 | 262 µs | 314 µs | 210 µs | 291 µs |
| 70° | 2 | 85471 | 41150 | 62305 | 31314 | 264 µs | 129 µs | 221 µs | 123 µs |
| 70° | 8 | 94558 | 53861 | 67341 | 48349 | 311 µs | 175 µs | 265 µs | 174 µs |
| 70° | 16 | 105345 | 70784 | 75225 | 71216 | 355 µs | 235 µs | 308 µs | 241 µs |

The Nucleo in cycles, the setup included; the Sunton per line. The fan of 24 lines on the Sunton by `draw`: 3.1 ms at opt-level 3, 3.4 ms at s (by rows before the runs: 3.5 and 6.3 ms).

46. A steep line by columns 1.4 to 2.1 times faster than by rows; at 70° and width 2 about twice, on both boards. A steep line by columns is cheaper than the rows were before the runs: 123 against 187 µs on the Sunton at opt-level 3.
47. The gain shrinks with the width: a column's full run is a loop with a stride, a row's a memset; at 70° and width 16 on the Nucleo at opt-level 3, 5 %.
48. At 45° the two the same for a thin line, the rows faster for a wide one: `draw` takes the rows where |dy| = |dx|. A line within 45° of the horizontal by rows, of the vertical by columns. Left slower than the rows before the runs: at opt-level 3 on the Sunton, the lines between about 30° and 60°, 12 to 19 % (45° at width 2: 146 against 123 µs; 30°: 136 against 122); at opt-level s none.

### The slab, measured

The slab: the band `w` pixels wide around a line, cut by two vertical or two horizontal lines at pixel edges, a parallelogram (`primitives/src/slab.rs`). QuickDraw draws a line so (`DrawLine.a`; `rusty-quickdraw`, `LineSlab`): two parallel edges stepped together by one slope, each row one run, the bounding rectangle cutting the ends; without anti-aliasing, and a rectangular pen, up to 1.41 times thicker at 45°. The slab keeps the two sides of the thick line, `w·L ± cross(u, p)`, their sum the same at every pixel: per row one bound stepped by an exact incremental division, the other five bounds of the two sides and three thresholds by adding constants, without a branch. The cuts half-open ranges of whole pixels, no anti-aliasing: two slabs cut at the same column tile. By rows only: consecutive bytes, in row strips as in a frame.

A thick line as a slab (`Slab::line`): cut across the major axis at the pixels whose centres lie within the segment, the ends straight, not square to the line. A trace's segment: cut at the columns of its two samples. On the PC, 3025 slabs (both cuts, ranges anywhere, off the screen, thick lines): exact against the per-pixel levels; slabs over each other; the segments of a trace with no pixel drawn twice and no column empty; a thick line as a slab the same as `Line` more than the width plus 2 pixels from its ends.

| angle | width | Nucleo s, rows | Nucleo s, slab | Nucleo 3, rows | Nucleo 3, slab | Sunton s, rows | Sunton s, slab | Sunton 3, rows | Sunton 3, slab |
|---|---|---|---|---|---|---|---|---|---|
| 0° | 2 | 8290 | 5399 | 6267 | 5115 | 35 µs | 23 µs | 29 µs | 18 µs |
| 0° | 16 | 19658 | 12968 | 15570 | 11253 | 70 µs | 48 µs | 53 µs | 33 µs |
| 30° | 2 | 50641 | 31840 | 37930 | 28020 | 159 µs | 103 µs | 136 µs | 87 µs |
| 45° | 2 | 61478 | 39129 | 41490 | 28925 | 196 µs | 128 µs | 146 µs | 98 µs |
| 45° | 16 | 80805 | 58463 | 60522 | 48893 | 262 µs | 193 µs | 210 µs | 161 µs |
| 70° | 2 | 85467 | 50163 | 61650 | 41892 | 265 µs | 163 µs | 220 µs | 132 µs |
| 70° | 8 | 94557 | 53827 | 66422 | 43714 | 311 µs | 193 µs | 269 µs | 162 µs |
| 70° | 16 | 105353 | 58655 | 74374 | 47092 | 355 µs | 214 µs | 313 µs | 183 µs |

The Nucleo in cycles, the setup included; the Sunton per line. The rows the runs of `Line::rows`.

49. The slab 1.2 to 1.8 times faster than the rows, in every case, on both boards and at both opt-levels; faster than the rows before the runs at every angle (the Sunton at opt-level 3, 45° at width 2: 98 against 123 µs; 70°: 132 against 187).
50. Against the columns at 70°: the columns faster at width 2 on the Sunton (124 against 132 µs), the slab faster from width 8 (162 against 179; at 16, 183 against 251). The slab needs no frame: rows in strips.
51. The cost: the ends of a thick line straight, not square to the line; invisible to about width 3, a chisel at a thick line's end between 30° and 60°. A line with square ends: a slab in the middle and two small triangles at the ends, only the ends' rows by the four edges of `Line`. For a trace the cut at the samples' columns is the right end: the segments tile.

### Square ends, measured

The thick line keeps its square ends, the exact rectangle: a box at any angle, anti-aliased. Its scan as the slab's: the sides and the ends each a pair of opposite edges, their sum the same at every pixel; per scan line one bound a pair stepped, the six bounds of the three thresholds by adding constants, without a branch; four divisions a pair at setup. Between the two ends only the sides bound a scan line; the ends' bounds stepped, not used. The ends' scan lines: those a corner may reach, the end's place ± w·|u along the scan line| / L, and 3 pixels (the tests fail at 0, pass from 1). The same frames as before: the PC tests exact for rows, columns and `draw`, the Nucleo's checksum unchanged, 2cb12d7b.

| angle | width | Nucleo s | Nucleo 3 | Sunton s | Sunton 3 |
|---|---|---|---|---|---|
| 0° | 2 | 8276 → 7917 | 6219 → 7042 | 35 → 34 µs | 29 → 27 µs |
| 30° | 2 | 50643 → 36963 | 38150 → 30446 | 158 → 122 µs | 136 → 89 µs |
| 45° | 2 | 61483 → 45416 | 41052 → 32270 | 196 → 151 µs | 146 → 102 µs |
| 70° | 2 | 85471 → 59246 | 62305 → 46765 | 264 → 195 µs | 221 → 133 µs |
| 70° | 16 | 105345 → 78666 | 75225 → 59213 | 355 → 286 µs | 308 → 223 µs |

The rows before (the runs) and now; the Nucleo in cycles, the setup included; the Sunton per line. The slab, the same lines with straight ends: 0.63 to 0.97 times the time of the rows now. The fan of 24 lines on the Sunton by `draw`: 2.5 ms at opt-level 3, 2.9 ms at s.

52. A slanted line 1.2 to 1.7 times faster than with the runs alone; faster than the rows before the runs at every angle and width on the Sunton (opt-level 3, 45° at width 2: 102 against 123 µs; 30°: 89 against 122). The slowdown between 30° and 60° gone.
53. A flat line: at opt-level s faster, at opt-level 3 on the Nucleo 5 to 13 % slower than with the runs alone (0° at width 2: 7042 against 6219 cycles): every row of a flat line crosses an end, and the ends' six bounds by constants cost more there than six steps of zero. Still 3.7 times faster than before the runs.
54. The slab stays faster, 3 to 37 %: its ends are no edges. The columns stay faster for steep lines in a frame (70°, width 2, the Sunton at opt-level 3: 89 against 133 µs).

### The rounded box, measured

The rounded box (`primitives/src/rbox.rs`): a box on whole pixels, the corners quarter circles of radius r, capped at half the shorter side (r = h / 2: a pill), filled, 3 levels. A pixel's level by its distance to the outline, as the thick line's: the straight sides on pixel edges, crisp; in a corner the circles of radius r + 1/3, r and r − 1/3. The corner a table (`Corner`): per row of the corner the column where level 1, 2 and 3 begin, 3 bytes a row; the four corners mirror it. Computed in sixths of a pixel, each circle walked by adding; a `const` for a radius known at compile time. A row of the box: a corner row its runs from the table, a row between the corners one fill; no state from row to row, in strips from any row. The use: a button, filled when focused, a frame when not.

On the PC: the table against a brute-force search, every radius 0 to 255; 3000 boxes exact against the per-pixel levels, clipped; in strips of 1 to 16 rows the same frames; boxes over each other; the level round(3 × area) at 22076 of 22140 corner pixels (radius 1 to 40), never more than one level off.

| case | Nucleo s | Nucleo 3 | Sunton s | Sunton 3 |
|---|---|---|---|---|
| button 224 × 32, r 8, the corner a const | 17048 | 15767 | 64.7 µs | 57.3 µs |
| the same, the corner at run time | 17926 | 16681 | 68.7 µs | 59.8 µs |
| pill 224 × 32, r 16 | 21981 | 19843 | 80.2 µs | 63.6 µs |
| panel 200 × 120, r 16 | 52219 | 49284 | 185.0 µs | 167.5 µs |
| the same, the corner at run time | 54196 | 51680 | 195.0 µs | 178.1 µs |
| plain box 224 × 32, r 0 | 12294 | 12029 | 44.9 µs | 46.3 µs |
| the corner alone, r 16 | 2303 | 2662 | 9.8 µs | 9.6 µs |
| the corner alone, r 255 | 32914 | 41766 | 167.4 µs | 165.3 µs |

The Nucleo in cycles (64 MHz), the best of 3; the Sunton per box, of 50. Flash on the Nucleo at opt-level s: `RoundBox::rows` 658 bytes, `Corner::new` 188, a table 3 bytes a row.

55. A button costs 1.3 to 1.4 times a plain fill of the same size: the 16 corner rows. Sending it, 224 × 32 in RGB565 at 40 MHz, takes 2.9 ms: the drawing 2 % of it.
56. The corner at run time adds 900 cycles on the Nucleo for r 8, 2000 for r 16; the Sunton 3 to 10 µs. A `const` corner costs nothing at run time, 3 bytes a row of flash.

The frame (`RoundBox::frame`): the box less the box `t` pixels in, its corners concentric, radius r − t, a second table. A pixel's level the lower of the outer box's and 3 less the inner box's: exact, as no pixel's centre lies on a threshold circle (in sixths the squared distances are 18 modulo 36, the radii's squares never). A row two groups of runs, left and right; a row where both boxes are straight two fills of `t` pixels. On the PC: 3000 frames, 1 to 12 thick, exact against the per-pixel levels, clipped and in strips; the inner box within the outer's full part.

| case | Nucleo s | Nucleo 3 | Sunton s | Sunton 3 |
|---|---|---|---|---|
| button 224 × 32, r 8, filled | 17062 | 15762 | 65.3 µs | 57.2 µs |
| the same, a frame 2 thick | 25043 | 18406 | 102.0 µs | 58.8 µs |
| the same, a frame 1 thick | 23310 | 16570 | 90.0 µs | 48.7 µs |
| a focus move: two button boxes cleared, one a frame, one filled | 64217 | 56549 | 237.7 µs | 188.7 µs |

Flash on the Nucleo at opt-level s: `RoundFrame::rows` 1524 bytes.

57. A frame costs 1.0 to 1.6 times the filled button though it writes a seventh of the pixels: each corner row two groups of runs, each about 300 cycles on the Nucleo. The rows where both boxes are straight, two fills: without them the frame took 39323 cycles at opt-level s.
58. A focus move draws in 1.0 ms on the Nucleo, 0.2 ms on the Sunton; sending the two buttons, 224 × 64 in RGB565 at 40 MHz, takes 5.7 ms.

### The trace, measured

Four traces across the screen, an oscilloscope's: a sine, a sine with noise, a square wave, a chirp to a period of 8 columns; 240 samples a column apart, or 60 four apart. Three ways: a thick line a segment (`Line::draw`, square ends, the segments overlapping at the samples); a slab a segment, cut at the two samples' columns (the segments tiling); by columns (`primitives/src/trace.rs`): per column one vertical run from the lowest to the highest y of the polyline in the column, widened by w/2 up and down, levels 1 and 2 at the ends, in 1/64 pixel, no setup per segment. On the PC the columns exact against a per-pixel reference, 3000 traces.

| samples | width | Nucleo s: lines | slabs | columns | Sunton s: lines | slabs | columns | Sunton 3: lines | slabs | columns |
|---|---|---|---|---|---|---|---|---|---|---|
| 240 | 1 | 6224349 | 10287940 | 792833 | 19.6 ms | 33.1 ms | 2.0 ms | 15.8 ms | 25.2 ms | 1.6 ms |
| 240 | 2 | 6968091 | 14287176 | 822145 | 22.1 ms | 46.6 ms | 2.1 ms | 17.6 ms | 35.5 ms | 1.6 ms |
| 240 | 3 | 7797679 | 17945441 | 873869 | 25.0 ms | 58.9 ms | 2.2 ms | 19.8 ms | 44.8 ms | 1.7 ms |
| 60 | 2 | 2336244 | 5368361 | 706714 | 7.7 ms | 17.7 ms | 1.8 ms | 6.2 ms | 13.9 ms | 1.3 ms |

The Nucleo in cycles at 64 MHz (240 samples, width 2, at opt-level 3: 5521523, 10536538, 718577). Pixels lit at 240 samples, width 2: lines 19341, slabs 20815, columns 10254.

59. By columns 8 to 22 times faster than by lines: 13 ms a frame on the Nucleo, 2 ms on the Sunton, against 109 ms and 22 ms. The author: the columns look worst. Their thickness vertical: a steep part, the chirp's, the noise's, a run of a pixel or two across, half the pixels of the lines.
60. The slab the slowest: a segment one column wide, steep, its rows each a row of bounds; `Line::draw` takes the columns for a steep segment.
61. The cost a segment, not a pixel: at 60 samples the lines take a third of the time at 240.
62. Agreed: no columns for graphs; a graph's trace by thick lines. The columns perhaps for a logic analyser's traces.

The lines' time split, the Nucleo, four traces, width 2 (`Line::draw_setup`: `draw`'s setup without a scan line):

| | samples | `Line::new` | `draw`'s setup | the scan lines | all |
|---|---|---|---|---|---|
| opt-level s | 240 | 426349 (6 %) | 1831497 (26 %) | 4713018 (68 %) | 6970864 |
| opt-level s | 60 | 108610 (5 %) | 454909 (20 %) | 1765242 (76 %) | 2328761 |
| opt-level 3 | 240 | 353685 (6 %) | 1663627 (30 %) | 3508523 (63 %) | 5525835 |

A segment at 240 samples, opt-level s: 445 cycles `new`, 1915 the setup (the divisions of the two pairs, no divider), 4929 the scan lines.

63. The setup a third, the scan lines two thirds. A segment one column long, 2 wide: its scan lines run 3 pixels past each end, about 7 of them, each through the four edges; the ends the most of the work, the sides a scan line or two.
64. QuickDraw frames a polygon as a line a segment (`FrPoly`: `MoveTo`, then `DoLine` to each point), the rectangular pens overlapping at the joints; rusty-quickdraw's `Polyline` the union of the segments. scikit-image draws no thick line: Zingl's thin anti-aliased line, a polygon's perimeter of thin lines.

### The polyline, measured

The thick polyline (`primitives/src/polyline.rs`): the points within w/2 of the samples' polyline, each segment's band cut square at its two samples and a disc at every sample: round joints, round ends, w across at every angle. By columns: per column the union of the bands and discs that reach it, one run of levels 1 2 3 2 1. A segment's setup a square root and a division, 32 bits, in a ring as the columns move; the discs' half-chords a table, once a polyline. In 1/64 pixel. On the PC, 2000 polylines against the distance to the polyline in floating point: never more than a level off, the same level at 99.6 % of the pixels near it; in strips the same frames.

| samples | width | Nucleo s: lines | polyline | Nucleo 3: lines | polyline | Sunton s: lines | polyline | Sunton 3: lines | polyline |
|---|---|---|---|---|---|---|---|---|---|
| 240 | 1 | 6185366 | 2471015 | 4860779 | 1973769 | 19.5 ms | 8.2 ms | 15.9 ms | 5.9 ms |
| 240 | 2 | 6920964 | 3121534 | 5537823 | 2582015 | 22.0 ms | 10.5 ms | 17.7 ms | 7.9 ms |
| 240 | 3 | 7745092 | 3350206 | 6216792 | 2735020 | 24.9 ms | 11.5 ms | 20.0 ms | 8.5 ms |
| 60 | 2 | 2315831 | 1751654 | 1897178 | 1339232 | 7.7 ms | 5.8 ms | 6.3 ms | 4.1 ms |

Pixels lit at 240 samples, width 2: lines 19341, polyline 19457.

65. The polyline 2.1 to 2.5 times faster than the lines at 240 samples: on the Nucleo 49 ms a frame of four traces at opt-level s, 40 ms at 3; on the Sunton 10.5 ms and 7.9 ms. At 60 samples 1.3 to 1.5 times.
66. The cost a column, not a segment: about ten bands and discs a column at width 2, a sample a column. The Nucleo's profile: the union of the bands and discs 44 %, the writes down the column the most of the rest; the writes first by a check a pixel (65 cycles a pixel), then a stride over one slice (13 % faster). Skipping a band by its reach across, a division a segment: slower.
67. A real oscilloscope has many samples a pixel column (Keysight's 6000 Series: 8000 points a column, all drawn) and draws each column from the lowest sample to the highest (peak detect, intensity graded); with fewer samples than columns it joins the dots, by vectors or sin(x)/x. The columns of `trace.rs` the first case, the polyline the second.
68. The author: embedded, no thousands of samples a column; a sample a column at most.
69. The simplest trace (`trace::vlines`): column i one vertical run from the lower to the higher of samples i and i + 1, a pixel wide, level 3, no anti-aliasing. Four traces of 240 samples: the Nucleo 203227 cycles at opt-level s (3.2 ms), 257427 at 3; the Sunton 0.69 ms at both. Against the polyline at width 2: 15 times faster on the Nucleo, 11 to 15 on the Sunton; 9597 pixels lit against 19457.
70. The author: the vertical lines look worst. Dots (`trace::dots`): a sample's pixel a column, nothing between. Four traces of 240 samples: the Nucleo 40162 cycles at opt-level s (0.63 ms), 33132 at 3; the Sunton 98 µs; 957 pixels lit. The Nucleo's harness at times reads 0 cycles, its timer not counting after a reset: a second run the figures.
71. Agreed, the author: while the data changes, the vertical lines, or the dots where time is short; once the sampling stops, anti-aliased lines: the polyline, round at the joints, w wide.
72. The live trace by averaged dots (the Sunton's key `a`, `bench/sunton/src/live.rs`): per column and channel a moving average `avg += (new − avg) >> k` in 1/256 pixel; where its row changes, the old dot erased (another channel's dot kept) and the new one put. Four channels, each a sine and a harmonic, the harmonic's phase moving 6° to 9° a frame, ±1 pixel of noise. The author: as good a display as expected for a live display.

| k | columns changed a frame (of 960) | drawing | sent a window a pixel | a window a column | the whole frame |
|---|---|---|---|---|---|
| 2 | 708 | 1.77 ms | 99.2 ms | 50.0 ms | 23.7 ms |
| 3 | 627 | 1.71 ms | 87.9 ms | 44.3 ms | 23.7 ms |

The Sunton at opt-level s, RGB565, 40 MHz; the drawing includes the signal's 1920 sines a frame. With ±4 pixels of noise on the fixed test signals: 514 columns at k 2, 257 at k 3; the whole frame still the fastest at k 2, a window a column at k 3 (18.1 ms).

73. A window costs about 70 µs whatever its size: the window's commands and the DMA started and awaited for each small transfer. Sending the changes pays only below about 340 windows a frame; a moving signal changes most columns, and the whole frame, 23.7 ms, wins: about 40 frames a second. The window's cost a candidate to measure and lower: it counts for every box sent, the menu's too.
74. Agreed, the author: the live display sent whole, once a frame; no windows of the changes. The window's cost not pursued now.

### Celis's thick line, measured

nano9_raster's Celis line (`celis::ThickLineFillAa`, MIT) against the thick line by rows: `primitives/src/celis.rs`, nano9_raster 0.1.0 from crates.io used as it is. Celis: the four corners of the box, the spokes at the two end points; the rows filled between the two chains of Bresenham lines from the lowest corner to the highest; then the four edges by Zingl's anti-aliased line, biased outward, each pixel the larger level. Integer only: the width, an `f32` used once as `(wd / 2.0) as isize`, made an integer. The port equals nano9_raster's own on 3000 lines, pixel for pixel. A second rule for the corners: Celis takes `half` steps along a Bresenham line across, a step √2 on a diagonal; the true width takes `round(half · (dy, -dx) / L)`, one integer square root and a rounded division per line.

| the width across, nominal 17 | 0° | 30° | 45° | 70° |
|---|---|---|---|---|
| Celis, by steps | 17.0 | 19.9 | 23.6 | 18.1 |
| Celis, the true width | 17.0 | 17.1 | 18.0 | 18.1 |

The levels against the exact area of each shape (Celis's box half a pixel longer at each end, the end pixels drawn whole), 300 lines, odd widths 1 to 17:

| | mean error, levels | worst |
|---|---|---|
| the rows | 0.06 | 1.06 |
| Celis, by steps | 0.35 | 3.00 |
| Celis, the true width | 0.16 | 2.91 |

A line of 100 pixels from the pixel (120, 120), code in flash. The Nucleo-G0B1RE at 64 MHz, Rust at opt-level s, Celis's best (`bench/nucleo/run_celis.sh`):

| angle | width | rows | Celis | Celis, true width |
|---|---|---|---|---|
| 0° | 3 | 0.12 ms | 1.83 ms | 1.84 ms |
| 0° | 17 | 0.36 ms | 2.18 ms | 2.17 ms |
| 30° | 3 | 1.07 ms | 2.87 ms | 2.87 ms |
| 30° | 17 | 1.36 ms | 3.41 ms | 3.34 ms |
| 45° | 3 | 1.36 ms | 2.80 ms | 2.81 ms |
| 45° | 17 | 1.67 ms | 3.45 ms | 3.28 ms |
| 70° | 3 | 1.63 ms | 3.81 ms | 3.82 ms |
| 70° | 17 | 1.95 ms | 4.45 ms | 4.44 ms |

At opt-level 3 the rows faster, Celis slower: Celis 3.1 to 21 times the rows' time. The stack 1488 bytes at opt-level s, Celis's queues included; the rows alone 680 bytes.

The Sunton ESP32-C3 at 160 MHz, each line drawn 50 times (`bench/sunton/`, key `k`):

| angle | width | rows | Celis | Celis, true width |
|---|---|---|---|---|
| 0° | 3 | 20 µs | 391 µs | 380 µs |
| 0° | 9 | 28 µs | 411 µs | 412 µs |
| 0° | 17 | 46 µs | 457 µs | 457 µs |
| 30° | 3 | 131 µs | 507 µs | 507 µs |
| 30° | 9 | 153 µs | 547 µs | 545 µs |
| 30° | 17 | 174 µs | 611 µs | 599 µs |
| 45° | 3 | 164 µs | 559 µs | 559 µs |
| 45° | 9 | 174 µs | 621 µs | 598 µs |
| 45° | 17 | 213 µs | 694 µs | 658 µs |
| 70° | 3 | 196 µs | 685 µs | 686 µs |
| 70° | 9 | 235 µs | 729 µs | 730 µs |
| 70° | 17 | 245 µs | 800 µs | 800 µs |

43. Celis is 2.0 to 21 times slower than the rows: the edges feed the spans a pixel at a time through iterators, each anti-aliased edge pixel passes a queue, and the edges are drawn again over the fill. The true width costs nothing more than the steps.
44. Celis is less accurate: the corners on whole pixels, the edges Zingl lines between them; a worst error of 3 levels, a pixel fully on where the box has none or the reverse. The true width halves the mean error and keeps the width within a pixel of the nominal.
45. The thick line stays the rows of `line.rs`. Integer only, Celis is a one-line change of the width; the true width a change of the corners.

### The quadratic Bézier, measured

An integer quadratic Bézier, as opposed to nano9_raster's floating point (`integer_bezier.rs`, `QuadBezierInt` and `QuadBezierIntAa`; untracked in the local clone of nano9_raster), read as it is: `primitives/src/bezier.rs`, the original copied into `primitives/tests/original/`. The curve sampled at 2^k parameter steps by forward differences, 24 fraction bits, so that a chord stays within 1/8 pixel of the curve; each chord between two samples an exact line, its step along the minor axis set up by a division by shift and subtraction, its phase by shift and addition; aliased, the samples snapped to pixels; anti-aliased, the samples kept and the coverage split across the curve per step of the major axis, Wu's line on the chords. No multiply or division in the loops; every value an `i128`, so that coordinates over the whole `isize` fit. The same code generated at `i64`, 24 fraction bits, and at `i32`, 10 fraction bits. On 2000 random curves of a screen of 240 × 240: `i64` the same points in the same order as `i128`; `i32` the same pixels aliased, 0.16 % of the pixels one level apart anti-aliased.

Four curves into a frame buffer of 240 × 240 at 3 levels, code in flash: a gentle arc across the screen, a strong arch, a sharp turn, a small curve. The Nucleo-G0B1RE at 64 MHz, Rust at opt-level s, the faster here (`bench/nucleo/run_bezier.sh`); the Sunton ESP32-C3 at 160 MHz, each curve drawn 20 times (`bench/sunton/`, key `b`). On the boards the frames of `i64` and of `i32` equal those of `i128`.

| curve | mode | pixels | Nucleo, i128 | i64 | i32 | Sunton, i128 | i64 | i32 |
|---|---|---|---|---|---|---|---|---|
| gentle arc | aliased | 341 | 3.14 ms | 1.69 ms | 0.81 ms | 1056 µs | 485 µs | 244 µs |
| gentle arc | anti-aliased | 341 | 4.91 ms | 2.61 ms | 1.26 ms | 1314 µs | 639 µs | 344 µs |
| strong arch | aliased | 703 | 9.26 ms | 4.96 ms | 2.11 ms | 2787 µs | 1240 µs | 596 µs |
| strong arch | anti-aliased | 703 | 16.21 ms | 8.18 ms | 3.23 ms | 4066 µs | 1844 µs | 873 µs |
| sharp turn | aliased | 350 | 4.69 ms | 2.50 ms | 1.07 ms | 1432 µs | 636 µs | 308 µs |
| sharp turn | anti-aliased | 350 | 7.29 ms | 3.76 ms | 1.59 ms | 1869 µs | 860 µs | 428 µs |
| small curve | aliased | 114 | 1.99 ms | 1.05 ms | 0.42 ms | 604 µs | 259 µs | 120 µs |
| small curve | anti-aliased | 114 | 3.62 ms | 1.75 ms | 0.62 ms | 920 µs | 398 µs | 174 µs |

The pixels: those lit anti-aliased. The stack 1404 bytes at opt-level s on the Nucleo.

The split of `i32` (`bench/nucleo/run_bezier_split.sh`; the Sunton, key `b`): the samples alone, then the chords set up, then the walk of the pixels without writes, then the writes, each the difference of two stages. The Nucleo, opt-level s, cycles:

| curve | mode | chords | samples | chords set up | walk | writes | a chord | walk a pixel |
|---|---|---|---|---|---|---|---|---|
| gentle arc | aliased | 16 | 4966 | 10715 | 39161 | 5114 | 669 | 114 |
| gentle arc | anti-aliased | 16 | 4438 | 13560 | 69366 | 10560 | 847 | 203 |
| strong arch | aliased | 64 | 18608 | 44490 | 82900 | 10714 | 695 | 117 |
| strong arch | anti-aliased | 64 | 16496 | 61855 | 147143 | 22204 | 966 | 209 |
| sharp turn | aliased | 32 | 9515 | 22085 | 42391 | 5514 | 690 | 121 |
| sharp turn | anti-aliased | 32 | 8459 | 27689 | 74465 | 11155 | 865 | 212 |
| small curve | aliased | 16 | 4966 | 11068 | 13295 | 1764 | 691 | 116 |
| small curve | anti-aliased | 16 | 4438 | 15652 | 23495 | 3595 | 978 | 206 |

The Sunton, the strong arch anti-aliased: samples 14 µs, chords set up 228 µs (3.6 µs a chord), walk 542 µs (0.77 µs a pixel), writes 75 µs; the gentle arc aliased: 10, 32, 183 and 12 µs.

46. The `i128` costs a factor of 3.7 to 5.8 against `i32`, on both boards; `i64` about half of it. For screens of 240 to 320 pixels `i32` with 10 fraction bits is enough: the same aliased pixels, anti-aliased one level apart on 0.16 % of the pixels.
47. Even at `i32` a thin curve costs 150 to 350 cycles a pixel on the Nucleo, 115 to 245 on the Sunton: a curve of 341 pixels 0.81 ms on the Nucleo, against 0.12 ms for a straight line of 100 pixels, 3 wide, by the rows of `line.rs`.
48. The walk of the pixels takes the most time: 43 to 71 % on the Nucleo, 55 to 77 % on the Sunton; 115 to 120 cycles a step aliased, about 210 anti-aliased, on the Nucleo; the iterators per pixel, a chord's `next` within the curve's `next`, each an `Option`. The setup of the chords 14 to 36 % of the time, 650 to 1000 cycles a chord on the Nucleo; the samples 5 to 16 % on the Nucleo, 1 to 4 % on the Sunton; the writes 4 to 11 %. To speed up: the chords' pixels in a plain loop or as runs, not through iterators, before the divisions.

## 8 bpp or 4 bpp

The pixel is a plain CLUT index; the layered pixel of bit fields is dropped. The depth follows from the count of colours in one region, not from a split of the bits.

1. An anti-aliased element takes an ink of 3 consecutive CLUT indices, the full colour first (The setup, 2). An element without anti-aliasing takes a solid ink, 1 index. An ink owns its 3 entries: two inks do not share a blend, a blend used twice is stored twice.
2. At 4 bpp the screen has 16 colours, one CLUT for the whole screen as a rule: the background and 5 anti-aliased inks, or the background, 2 anti-aliased inks and 9 solid colours. The graph of a four-channel oscilloscope alone takes 16: background 1, grid 1, four anti-aliased traces 12, trigger marker and cursor 2. A menu beside the graph needs 8 bpp, or fewer traces, or a CLUT per region (Open 2), the exception.
3. The menu of minimal-ui at 4 bpp, the default light theme: 18 colours; 15 with the status text in the colour of the content's text.
4. At 8 bpp a region has 256 colours: the menu and the graph fit in one CLUT.
5. The cost of the plain index against the layered pixel: an overlap is not composited. Between inks the last write wins, and an edge blends towards the background, not towards the element below; within an anti-aliased ink the higher coverage (The setup, 4). A layer is erased by drawing the region again, not by clearing the layer's bits.
6. A frame of 240 × 240: 57600 bytes at 8 bpp, 28800 bytes at 4 bpp.
7. For menus alone, 2 bpp with a tile map, as in minimal-ui, takes half the RAM of 4 bpp and gives more colours: 4 a tile, 11 roles.
8. One source writes both depths: `minimal-draw/src/ink.rs`, the depth a constant at compile time. Measured on the pixel writes of `primitives/`: the code for both depths, compiled at 8 bpp, gives the same instructions as the code for 8 bpp alone.

## The comparison with LVGL in RGB565

For one pixel sent, 240 × 240, a full frame or strips:

| | LVGL, RGB565 | the engine, software | the engine, clut-dma |
|---|---|---|---|
| frame buffer | 115200 bytes | 57600 bytes; the CLUT in flash | 57600 bytes; the CLUT in flash |
| strip in partial mode, 24 rows | 11520 bytes | 5760 bytes; the CLUT in flash | 5760 bytes; the CLUT in flash |
| draw | every layer: read the destination, unpack, mix three channels, pack | an index from an ink | an index from an ink |
| an indexed image | converted to ARGB8888 first | copied as stored | copied as stored |
| removing text over a trace | every layer below drawn again | the area drawn again, in indices | the area drawn again, in indices |
| send | DMA | one CLUT lookup | none |

The lookup at the send replaces LVGL's unpacking and blending: the blend moves from draw time to send time and becomes a table lookup. In partial mode LVGL renders every pixel of the area sent; the engine looks up every pixel of the area sent. The engine is expected to win in software; to measure (To check 8). clut-dma removes the last lookup.

## Partial rendering

LVGL's partial mode works with the engine: strips of I8, half the RAM of RGB565 strips; two strips in ping-pong for the RAM of one RGB565 strip. Anti-aliasing and transparency stay lookups in the CLUT: no blending at run time. The cost: no persistent frame; the graph area rendered again on a change of a trace. A full frame stays an option where the RAM allows, for a graph owned by the application. Strips in columns where traces are functions of x.

1. The RAM: a tenth of a 240 × 240 screen, 24 rows, takes 5760 bytes in I8 against 11520 in RGB565. The floor becomes LVGL's own, 32 to 48 KiB of RAM, not the full frame of 57600 bytes.
2. The CPU per pixel: an anti-aliased edge writes the index of the edge's coverage from an ink; a glyph writes the index of each 2-bit coverage; transparency is an entry of the CLUT. LVGL in RGB565 multiplies per channel for each of these. Solid fills cost the same on both sides.
3. The one cost per pixel LVGL in RGB565 does not have: the expansion, one lookup per pixel in software. clut-dma removes the expansion: one strip sent while the CPU renders the next, as the feature `clut-dma` of minimal-ui with two tile rows in ping-pong.
4. Strips in columns: the panel takes any window. Segment x of a trace, from sample x to sample x + 1, writes columns x - 1 to x + 1 only: x + 1 where steep; x - 1 where steep and the first step, rounded on the y axis, falls left of x. A strip of columns walks the segments over the strip's own columns, one before and one after; a strip of rows all the segments of every trace.
5. Tested in the first step's program: the scene rendered in strips of 24, 7 and 1 rows and columns, each in a buffer of the strip's own size, equals the whole frame. A strip of columns without the segment before or without the segment after the strip differs: the test catches either omission.
6. The scope: the samples kept by the application anyway, the traces drawn again from the samples per strip, as tinySA and NanoVNA do with cells, now anti-aliased.

## Rows and columns: the drawing model, proposed

Some elements are best drawn in rows, others in columns. Text and menus in rows. Oscilloscope traces and the lanes of a logic analyser in columns: x only increases, so a column touches the trace's own segments only. Two ways to draw both on one screen: a full frame buffer, or one pass per region, each region in the region's own order.

1. Passes per region. The background in strips of rows; the graph window in strips of columns, for example 8 pixels wide and as high as the graph window. Each strip sent through a window of the panel.
2. The panel keeps the last pixels sent: no layering on the panel. A region's pass draws every pixel of the region: grid, traces, cursor, the text over the graph. The regions do not overlap: no pixel sent twice.
3. A primitive is drawn by every region the primitive overlaps, clipped to the region. Rows or columns: a property of the region, not of the primitive. The engine's clip window serves both.
4. Each region drawn again on a change of the region's own content. The menu on a key; the graph window every frame, the rest of the screen not sent.
5. A trace in a strip of columns: the segments chosen by index, strip k of width 8 with segments 8k - 1 to 8k + 8, about 10 per trace. No walk over all segments, no division; Wu's line as now. The traces cost what the whole frame costs: 6.7 ms on the Nucleo, against about 14 ms in 10 strips of rows.
6. The RAM, a graph window of 240 × 200 in 8 bpp, strips 8 wide: a strip of 1.6 KB; two in turn 3.2 KB; in software two RGB565 buffers of 3.2 KB besides; with clut-dma no RGB565 buffer. Estimated, not measured.
7. The full frame buffer: the case of one region, one strip over the whole screen. 57.6 KB at 240 × 240, 76.8 KB at 320 × 240: the STM32G0B1, not the small parts. A change drawn into the frame alone; a trace removed by drawing the trace's area again, the grid and the other traces included. The same engine for both: the choice per board.
8. Popups. Designed without popups by preference: a message in a status row, a region of the row's own. A popup message, where needed: a region of the popup's own, the graph split into four rectangles around the popup, a band above, a band below, a piece left and a piece right. Each piece in strips of columns as before; the four pieces dimmed by a second CLUT while the popup is open. Closed: the graph one rectangle again, the popup's area drawn on the next frame. A third pass over the graph rejected: the popup sent again each frame over a graph sent below, a flicker at the frame rate.
9. Tearing. The panel refreshes from top to bottom; strips of columns tear on a vertical line, strips of rows on a horizontal line. Only a send in step with the panel's TE signal, faster than the refresh, avoids either.
10. The costs. A window command per strip: 30 strips of 8 columns a frame, about 0.5 ms on the Nucleo by registers, about 1.5 ms on the Sunton by `esp_lcd`, estimated from the measured 0.5 ms per 10 strips. Strips of 16 columns halve the count for twice the RAM.

Two strips of one row in ping-pong, the least RAM, 480 bytes with clut-dma, considered and set aside: a renderer per row, each primitive with a state per row, and a trace touching most rows; a heavy row stalls the send. The strips of columns give the traces the same low cost with the engine as now.

The pixel of the graph: decided, a plain CLUT index ("8 bpp or 4 bpp"). The layered pixel of a background and a foreground of 4 bits each is dropped.

## Two routes, compared

Nothing decided. Route A: minimal-ui at four layers of 2 bits: the menus and the primitives in one crate, on one 8 bpp frame. Route B: LVGL with the engine as a draw unit, as the plan above.

Route A in short: a pixel is four layers of 2 bits, 4 × 4 × 4 × 4 = 256 entries; every primitive (line, thick line, circle, disc, arc, rect, text) takes a layer 0..3 and writes the larger coverage into the layer's bits; the CLUT from five colours, the background and one colour per layer, layer 3 on top; a layer cleared by an AND. The layer is the unit of erasure: what moves alone, such as a trace, a cursor or a readout, has a layer of the item's own. The primitives of DRAW-PLAN.md carry over: each produces a coverage, and only the write changes. The menus of minimal-ui move from 2 bpp tiles to the layers; the mapping of the menus onto the layers to design.

The same format can serve as SVGA instead: a pixel an index into any 256 colours, such as a colour cube of 6 × 7 × 6 and 4 greys, or the colours of the application; a write stores the index. No exact overlay, and no anti-aliasing without ramps in the CLUT; in return any picture, images and icons reduced to the palette at build time, and colour cycling by a change of the CLUT. The expansion, clut-dma and the strips stay the same: the meaning of the bits lies in the CLUT and the write rule, a choice per region.

The user interface is written by an agent from a description, not by a person reading an API: the reader of the API is the agent. minimal-ui is made so already: SKILL.md (one file, `forms.rs`), `check()` at compile time (the layout, the ids, the paths through the forms), the preview on the PC as braille or PNM, STYLE.md as the checklist.

| | A: four layers with minimal-ui | B: LVGL with the engine |
|---|---|---|
| who writes the interface | an agent, from a description, by SKILL.md | a person or an agent, by LVGL's API |
| the surface for the agent | minimal-ui's items; six primitives with a layer | about 40 widgets, many style properties, layouts, events |
| the agent's knowledge | SKILL.md and STYLE.md: a small closed set | training data: LVGL 8 and 9 differ, a mix of the two expected |
| mistakes caught | at compile time by `check()`; a check of the layers possible: a moving item alone in a layer | at run time, few |
| the preview | on the PC, the same bytes as on the board: a frame compared byte for byte | LVGL's simulator; the engine's frames on the PC |
| colours of the graph | 4 and the background per region | per region by the layout; the menus by LVGL's theme |
| flash | estimate: under 60 KiB with the menus, the fonts included | measured: 101416 bytes of LVGL without a renderer, plus the engine and the application |
| RAM | menus 2.3 KiB measured; the graph 5760 bytes per strip of 24 rows, or 57600 for a full frame | about 8 KiB of heap measured, plus strips and stack |
| smallest parts | 64 KiB of flash | 128 KiB of flash and more |
| language | Rust | C |
| the ecosystem | none | large: designers, examples, a forum |
| licence | MIT-0 | the engine MIT-0; LVGL MIT |

1. Route A trades breadth for a small, closed surface: few widgets, few primitives, one way to do each, mistakes caught at build time, a preview equal to the board. For an interface written by an agent, the surface is the reader's whole world.
2. Route B brings breadth and familiarity: an agent knows LVGL from training, with the versions mixed. Touch interfaces with many kinds of widget, and work by people with LVGL's tools, favour route B.
3. Route A reopens two decisions: minimal-ui frozen (Agreed 1), LVGL in place of DRAW-PLAN.md (Agreed 2). INTENT.md of minimal-ui says "Not a graphics library": with route A, INTENT.md and DESIGN.md change; minimal-ui becomes 8 bpp with drawing calls.
4. The format, the CLUT and the test program serve both routes. Route B can follow route A later, as a second front end on the same format.

### Four layers or two, measured

The measurement belongs to the bit-field design, dropped ("8 bpp or 4 bpp"); the figures stay as a record.

The test program of the first step, at four layers: three scenes of 240 × 240, a scope, a Smith chart and a menu, each with a CLUT from five colours. Per scene the tests pass: the compositing exact, each layer removable, strips of rows and columns equal to the whole frame, aliased drawing, the layers drawn in any order. The circle and the disc of mui_2bpp equal the rounded exact coverage at 487355 pixels, radii 1 to 110; on a boundary of the rounding the lower level.

Two layers of 4 bits instead: the high half on top, the low half below, each half 2 bits colour + 2 bits coverage: 4 colours per half, anti-aliased. Exact between the halves; within a half a pixel holds one colour, the larger coverage winning, a tie to the shape on top. Measured against the full-precision reference, each shape exact:

| scene | split | pixels where two shapes of one half meet | differ from four layers by more than 32 | PSNR, against full precision |
|---|---|---|---|---|
| scope | four layers | none | | 33.46 dB |
| scope | the grid below; traces, cursor, text on top | 74 | 49 | 33.01 dB |
| Smith | four layers | none | | 40.77 dB |
| Smith | the chart below; sweeps, marker, text on top | 26 | 6 | 40.58 dB |
| menu | four layers | none | | 38.20 dB |
| menu | everything below | 631 | 317 | 32.44 dB |
| menu | the focus bar below, the text on top | 0 | 0 | 38.20 dB, equal to four layers |

1. The rule: shapes overlapping with anti-aliased edges go into different halves. All text on top; the menu's backgrounds, the grid and the chart's lines below.
2. With the rule, two layers lose little against four: a few notches where traces cross each other or a readout, 0.5 dB in the scope. Without the rule the loss shows: text on the focus bar loses the text's edges.
3. Two layers give 4 colours per half against 1 per layer: a value on the focused row can take a colour of the value's own.
4. Clearing the top half, `p &= 0x0F`, clears the menu's text as well: a trace update clears the top half inside the graph's rectangle only, and draws the traces and the graph's readouts again. The menu and the graph as separate rectangles, as the regions.

A tint in a fifth bit: bottom 3 bits (1 bit colour + 2 bits coverage), a tint bit, top 4 bits, 8 × 2 × 16 = 256 entries. The tint shows the bottom through a fixed colour at a fixed opacity, hard edges: a band between cursors, a gate, a mask, an edit highlight. Fixed transparency, made in the CLUT, no free transparency. Measured at 1/3: a band between the cursors in the scope, boxes behind the readouts in the Smith chart, an edit band on a menu row; against the same band drawn as a shape of the top half at coverage 1, the tint as a flag of the top colour. Both against a reference with every shape and the tint exact:

| scene | the tint bit, PSNR against 2-bit exact | the band in the top half, PSNR against 2-bit exact | pixels where a shape on top hides the band |
|---|---|---|---|
| scope | 43.74 dB | 39.47 dB | 519 |
| Smith | 54.35 dB | 53.37 dB | 687 |
| menu | equal | 40.89 dB | 697 |

5. The tint bit costs nothing measurable: the figures of the two-layer split without a tint.
6. The band in the top half loses the tint under every pixel of a trace or of text, edges included: text in the band gets a dark seam.
7. The cost: 2 colours below instead of 4. Enough for the three scenes: a grid, a chart, a focus bar.
8. Clearing the tint: `p &= ~0x10`.

## clut-dma

1. A whole frame in one request: clut-dma reads the I8 frame and the CLUT, and sends RGB to the SPI. No target buffer, no second DMA, no CPU per line; one interrupt at the end. Against DMA2D on a whole frame, an RGB565 target of 115200 bytes saved (240 × 240); against DMA2D or software line by line, 960 bytes of line buffers and 240 handoffs of the CPU saved. Below, "A whole frame in one request".
2. The 8 bpp mode: DMA reads one byte per pixel; the byte is an index into a flat CLUT of 256 16-bit entries, RGB565 or RGB444, as in clut_dma's other modes; the hardware sends the RGB word over SPI. The CLUT is aligned at 512 bytes. No tile map.
3. The CLUT stays in system memory: 256 entries in flip-flops would be more than the whole engine.
4. The bus load rises: up to one CLUT read per pixel, fewer where a run of pixels repeats a colour. The budget below.
5. A CLUT word is read only when not held: the last word kept, as the 2 bpp mode now. One word held suffices; no more words, no larger buffer. The figures in the bus budget below.
6. A request starts at any pixel, not on a tile.
7. Each request names a CLUT. A region of the screen, such as the menu, can have a CLUT of the region's own.
8. The advantage of clut-dma at 8 bpp in CPU time: the expansion, and the power, as the CPU can sleep during a send. An estimate for software expansion on a Cortex-M0+ at 64 MHz: 5 to 8 cycles per pixel, 4.5 to 7.2 ms per frame of 240 × 240, 16 to 25 % of the frame time behind a wire of 28.8 ms (RGB565, 32 MHz). Measured on the STM32G0B1: 28 cycles a pixel at "z", 13 at opt-level 3 ("The software expansion measured").
9. Silicon with the same lookup exists: STM32 DMA2D (F4, F7, H7, some U5), NXP PXP, Renesas DRW. These write RGB into a RAM buffer for a second DMA; clut-dma streams straight to the SPI.
10. clut-dma runs only in the FPGA of the Tang Nano 20K. On the STM32G0B1, the ESP32-C3 and the RP2040 the expansion is software.
11. The work on the RTL happens in clut-dma's own sessions.

### A whole frame in one request

The send of a whole frame of 240 × 240 from an I8 frame:

| path | RAM beside the I8 frame | engines | the CPU during the send |
|---|---|---|---|
| DMA2D, the whole frame at once | an RGB565 target of 115200 bytes | DMA2D, then SPI DMA | two transfers started |
| DMA2D, line by line | 2 line buffers, 960 bytes | DMA2D and SPI DMA, chained per line | 240 handoffs: an interrupt and two starts per line |
| software expansion | 2 line buffers, 960 bytes | the CPU, then SPI DMA | each line expanded, 5 to 8 cycles per pixel |
| clut-dma | none | clut-dma alone | one request, one interrupt at the end |

1. Against DMA2D on a whole frame, clut-dma saves a frame buffer: 115200 bytes of RGB565, more than the I8 frame.
2. Against the paths line by line, the RAM saved is small, 960 bytes. The gain there is the orchestration: no 240 handoffs, no CPU per line. Line by line works, but the CPU stays bound to the send for the whole frame.
3. One request makes the send simple to own: one interrupt tells the application when the frame may be written again. The pattern of the speed gauge demo of clut-dma, the whole screen in one request, now at 8 bpp.
4. The frame time stays the wire's, and the wire carries RGB444, which DMA2D cannot produce: 21.6 ms against 28.8 ms for RGB565 at 32 MHz.
5. The I8 frame stays: 57600 bytes. clut-dma removes everything behind the frame, not the frame.
6. A name more accurate than "a poor man's DMA2D": an LTDC for SPI panels, driven by one request. LTDC is STM32's display controller: a frame buffer, L8 through a CLUT included, streamed to a parallel panel.

### The bus budget of the 8 bpp mode

Per 4 pixels, at worst: 1 read of the bitmap word, 4 pixels; up to 4 reads of the CLUT, one per pixel. 5 reads; per 8 × 8 tile 16 + 64 = 80 reads, against 20.2 at 2 bpp.

The output time of 4 pixels:

| format | bits | SPI at half the system clock (the STM32 maximum, the usual case) | SPI at the system clock |
|---|---|---|---|
| RGB444 | 48 | 96 cycles | 48 cycles |
| RGB565 | 64 | 128 cycles | 64 cycles |
| RGB666 | 72 | 144 cycles | 72 cycles |

RGB444 is the tightest case and sets the budget. A read takes 1 + W cycles at W wait states. The 5 reads fit in the output time of 4 pixels when 5 × (1 + W) ≤ 96: up to 18 wait states, with the SPI at half the system clock and RGB444. With the SPI at the system clock, 5 × (1 + W) ≤ 48: up to 8 wait states.

| CLUT in | wait states | 5 reads | share of the bus, SPI at half the system clock | share, SPI at the system clock |
|---|---|---|---|---|
| RAM | 0 | 5 cycles | 5 % | 10 % |
| flash, as the STM32G0 at 64 MHz | 2 | 15 cycles | 16 % | 31 % |
| flash | 5 | 30 cycles | 31 % | 63 % |

1. The throughput is not the limit: at worst, 4 colours in every 4 pixels, clut-dma keeps pace with the SPI up to 18 wait states at half the system clock, the usual SPI. At the system clock, up to 8.
2. The limit is the bus shared with the CPU. The CPU fetches instructions from flash; a CLUT in flash competes with the fetches: at 2 wait states 16 % of the cycles at worst, at half the system clock; 31 % at the system clock. The CPU's prefetch or cache softens the competition; the loss is to be measured.
3. A CLUT word is read only when not held: the last word kept, as the 2 bpp mode now. Measured on the scope scene of the first step (240 × 240, layout A), the SPI at half the system clock: 1.34 reads per 4 pixels; 62 of 14400 groups still need 5 reads. With a buffer of a few pixels: up to 18 wait states in RGB444, 24 in RGB565. The share of the bus: 4.2 % at 2 wait states, against 16 % at worst. One word held suffices; no more words, no larger buffer.
4. The CLUT in flash, RAM only where really needed. An instrument, not a television: a few CLUTs, fixed at build time, the RAM kept for the frame and the application. In flash the CLUT costs no RAM; the competition with the CPU's fetches stays small: 4.2 % of the bus at 2 wait states on the scope scene (point 3). In RAM the CLUT costs 512 bytes, only where the flash's wait states are high against the SPI divider.
5. The 4 CLUT reads follow the bitmap word in sequence, and the timing varies with the CPU's traffic. A buffer of a few pixels absorbs the variation, as the handoff register of clut_dma now.

## clut-dma on the SPI bus: the Tang Nano 1K, proposed

clut-dma as a small FPGA between the MCU and the panel. The MCU keeps the frame; the MCU's SPI DMA sends 8-bit indices; the FPGA looks up each colour and sends RGB to the panel. Not a DMA: the FPGA reads no memory. The bus master, the address logic and the request registers of clut_dma go; the lookup and the output stage stay.

The reason: the hardware expansion of the plan, testable on the MCUs of today (STM32G0B1, ESP32-C3, RP2040; the PY32F030, 8 KiB of RAM, for the 2 bpp mode, or I8 in small strips), not only on soft cores.

### Two chip selects

The FPGA is two SPI devices on one bus: a register device of the FPGA's own, and the display behind the FPGA.

| | CS_FPGA: the registers of the FPGA | CS_DISPLAY: the panel, through the FPGA |
|---|---|---|
| writes | the CLUTs, the active CLUT, the mode (pass-through, 8 bpp, 2 bpp), the window origin for 2 bpp | panel commands, passed through unchanged; pixel data after RAMWR (0x2C) and RAMWRC (0x3C), translated |
| reads | status (FIFO overflow, mode), version, the CLUTs read back | the panel's registers, in pass-through only, where the module wires SDO |
| D/C | ignored, or register address against data | passed to the panel |

1. The display stream stays standard: on CS_DISPLAY the MCU runs an ordinary ST7789 or GC9A01 driver. Only the pixel format changes, I8 in place of RGB565. No escape bytes in the stream.
2. Pass-through after configuration: an FPGA configured, the mode not yet set, forwards every byte unchanged, and the RGB565 driver of today works with the FPGA in place. The translation starts after the MCU sets the mode over CS_FPGA. Before the configuration is complete, nothing passes: below, "The start-up".
3. Regions: the region's CLUT selected over CS_FPGA, a few bytes; then the window and the pixels over CS_DISPLAY. Several CLUTs, loaded once into the block RAM, serve regions, popups and themes.
4. The 8 bpp mode translates each byte alone: the FPGA parses no CASET or RASET.
5. The 2 bpp tile mode needs the window's origin to index the tile map: the MCU writes the origin over CS_FPGA before each window. The tile map, 450 bytes at 240 × 240, is loaded once over CS_FPGA.
6. The read-back makes the FPGA checkable: the CLUTs, the status, the overflow flag, for a board check as `tools/board_check.py`.

### The resources

The GW1NZ-LV1 of the Tang Nano 1K, from memory, to check against Gowin's datasheet: 1152 LUT4, 864 flip-flops, 72 kbit of block RAM (9 KiB), one PLL; a 27 MHz oscillator on the board.

| part | where | size, estimate |
|---|---|---|
| SPI slave from the MCU: SCK, MOSI, MISO, CS_FPGA, CS_DISPLAY, D/C | logic | small |
| command tracking: the data after RAMWR and RAMWRC translated, every other byte passed | logic | small |
| CLUT, 256 × 16 bits | block RAM | 4 kbit per CLUT: room for several CLUTs |
| FIFO between the two clocks | block RAM or logic | small |
| SPI master to the panel, RGB565 or RGB444, the byte order of clut_dma | logic, from clut_dma | small |
| total | | a few hundred LUTs, against 638 for the whole clut_dma on the GW2AR-18; not synthesized |

A frame buffer does not fit: 9 KiB of block RAM holds neither an I8 frame (57600 bytes at 240 × 240) nor a 2 bpp frame (14400 bytes).

### The timing

The panel receives more bits than the MCU sends: RGB565 16 bits for 8 bits in, the panel's clock twice the MCU's; RGB444 12 bits for 8, 1.5 times.

| | MCU's SPI | panel's SPI | whole frame, 240 × 240 |
|---|---|---|---|
| today, STM32G0B1, RGB565 from the MCU | 32 MHz | 32 MHz | 28.8 ms |
| today, STM32G0B1, RGB444 from the MCU | 32 MHz | 32 MHz | 21.6 ms |
| with the FPGA, RGB565 | 31 MHz | 62.5 MHz, the ST7789's write cycle of 16 ns | 14.9 ms |
| with the FPGA, RGB444 | 32 MHz | 48 MHz | 14.4 ms |

1. The frame time halves against RGB565 and falls by a third against RGB444: the STM32G0's SPI stops at 32 MHz, the panel takes up to 62.5 MHz.
2. The CPU is free: the SPI DMA streams the I8 frame as stored, without expansion or line buffer.
3. The panel's maximum clock sets the ceiling: the ST7789 specified at 62.5 MHz; an ILI9341 specified far lower, often faster in practice.

### The constraints

1. SPI has no flow control: the FPGA keeps pace at all times. The panel's clock is at least twice the MCU's for RGB565, 1.5 times for RGB444; commands pass byte for byte. The FIFO absorbs the phase between the clocks, not a difference in rate. The overflow flag, read over CS_FPGA, catches a wrong clock setting.
2. Reading the panel through the FPGA needs the panel's SCK at the MCU's rate and the panel's SDO routed back to MISO: in pass-through only. Many modules have no SDO: panel reads stay out of version 1.
3. MISO is shared: the FPGA drives MISO only while CS_FPGA is active, high impedance otherwise.
4. The FIFO carries D/C and the edges of CS in order with the bytes: a CASET waits behind the expanded pixels, and the panel's CS rises only after the FIFO is empty.
5. The clocks: the input side clocked by the MCU's SCK; the output side from the PLL, SCK out through a DDR output primitive at about 62.5 MHz; a FIFO between the two clock domains. Plausible on the GW1NZ, to be confirmed by a synthesis.
6. As a product, an extra chip costs board space and BOM: a GW1NZ, a few dollars, against a faster MCU. As a demonstrator of the IP, cheap and convincing.

### The start-up

The FPGA loads the configuration from the FPGA's internal flash at power-up. A CS_DISPLAY transaction before the configuration is complete is lost. The FPGA is configured before the first CS_DISPLAY transaction. Three means:

1. A pull-up on the panel's CS: the panel stays deselected while the FPGA's pins are not yet driven. The pull-up protects the panel, but tells the MCU nothing.
2. A ready pin: the FPGA's DONE pin, or a user pin driven after the configuration, to an input of the MCU. One pin more.
3. A status read: the MCU reads a version register over CS_FPGA until the expected value returns. With a pull-up on MISO, an FPGA not ready reads 0xFF: the version is neither 0xFF nor 0x00. No pin more.

Proposed: 1 and 3; 2 where a pin is free. The same status read after a brown-out or a reconfiguration; the board check reads the status too.

### The pins, proposed

From the MCU: SCK, MOSI, MISO, CS_FPGA, CS_DISPLAY, D/C: 6 pins; a ready pin, optional: 7. To the panel: SCK, MOSI, CS, D/C: 4 pins. Pull-ups on the panel's CS and on MISO. Reset and backlight straight from the MCU. The pins and the clocks are agreed before use (AGENTS.md).

### The driver on the MCU

The flush of LVGL or of the engine:

1. Over CS_FPGA: the region's CLUT selected, only when the region changes.
2. Over CS_DISPLAY: the window, RAMWR, then the region's I8 bytes by SPI DMA, straight from the frame.

The software path without the expansion loop: the CPU does nothing during the send.

### A variant on a larger FPGA

A Lattice iCE40 UP5K (128 KiB of single-port RAM) or a Tang Nano 9K (58.5 KiB of block RAM, and PSRAM) holds the whole I8 frame. The MCU then sends masked writes, such as "set the bits of a mask over a span", and keeps no frame: an indexed smart display in the manner of EVE. A larger project, of another shape.

## DMA2D

STM32's Chrom-ART Accelerator (DMA2D) is a memory-to-memory engine, not a display controller. The facts below come from the DMA2D chapters of RM0456 (U5), RM0468 (H72x/73x) and RM0385 (F74x/75x), read on a third-party copy; ST's PDFs are authoritative.

| | F74x/75x | H72x/73x, U5 |
|---|---|---|
| modes | fill, copy, copy with format conversion, copy with conversion and blending | the same, and blending with a fixed foreground or background colour |
| input formats | ARGB8888, RGB888, RGB565, ARGB1555, ARGB4444, L8, AL44, AL88, L4, A8, A4 | the same, and YCbCr (foreground only) |
| output formats | ARGB8888, RGB888, RGB565, ARGB1555, ARGB4444 | the same |
| CLUT | 256 entries, ARGB8888 or RGB888; one for the foreground, one for the background | the same |
| output options | line offset, dead time between bus accesses, line watermark | the same, and red/blue swap, alpha inversion, byte swap for 8080 parallel displays |

1. The 8 bpp lookup matches: L8 in, a CLUT of 256 entries, RGB565 out.
2. DMA2D writes to memory. The output address steps through a rectangle: a fixed SPI data register is not a target. An SPI display needs a line buffer in RAM and a second DMA. A parallel display on the FMC can be written directly.
3. No RGB444 output: ARGB4444 is 16 bits per pixel, not the packed 12 bits of the panels. An SPI display gets RGB565: 28.8 ms of wire for 240 × 240 at 32 MHz, against 21.6 ms in RGB444.
4. No indexed output: "the output cannot be the indirect mode since no CLUT generation process is supported". DMA2D does not draw into the I8 frame. The engine draws with the CPU in any case.
5. The plan's CLUT entries are RGB565 or RGB444, and DMA2D cannot read either format. A DMA2D port needs a second CLUT in ARGB8888 (1024 bytes) or RGB888 (768 bytes), made by the tool from the same colours. An RGB444 CLUT has no use on DMA2D, as DMA2D has no RGB444 output.
6. The CLUT load "cannot work in parallel" with a transfer. A CLUT per region means a reload of up to 256 entries between transfers.
7. The blending modes are not needed: the blends are in the CLUT.
8. DMA2D exists only on large parts: STM32F42x/43x, F469/479, F7, H7, L4+, some U5. The STM32G0B1, the ESP32-C3 and the RP2040 have no DMA2D.
9. DMA2D does not replace clut-dma. clut-dma streams to the SPI without a line buffer, sends RGB444, and fits small MCUs.

### The CLUT: clut-dma against DMA2D

| | entry | CLUT of 256 entries | memory inside the engine | a CLUT swap |
|---|---|---|---|---|
| clut-dma | RGB565 or RGB444, 16 bits | 512 bytes, in flash or RAM | none | a new CLUT address in the next request; nothing copied |
| DMA2D | ARGB8888, 32 bits | 1024 bytes in flash or RAM, and a copy inside DMA2D | 256 × 32 bits per input, foreground and background: 2048 bytes | up to 1024 bytes loaded again, not during a transfer |
| DMA2D | RGB888, 24 bits | 768 bytes in flash or RAM, and a copy inside DMA2D | the same | up to 768 bytes loaded again, not during a transfer |

1. The CLUT of clut-dma is half the size of DMA2D's ARGB8888 CLUT, exists once, and can stay in flash: clut-dma reads the entries from flash or RAM while sending, with no copy in RAM. A CLUT per region and per theme costs flash only.
2. The benefit: clut-dma has no block RAM. An MCU with clut-dma pays only for the engine's logic: about 7000 gates for the present modes (clut-dma README.md), the 8 bpp mode not yet counted; an MCU without a display pays little for a clut-dma never used. DMA2D carries 2048 bytes of CLUT memory in the silicon, used or not.
3. The price: bus traffic. clut-dma reads up to one CLUT entry per pixel while sending; DMA2D reads none once the CLUT is loaded.
4. With regions and popups, CLUT swaps are frequent: for clut-dma a swap is free.

## Competitive on the STM32G0B1 and the ESP32-C3

The format, not clut-dma, carries the advantage. At 240 × 240, the panel of both measured boards; the wire times measured by minimal-ui, the CPU times estimates:

| | STM32G0B1 | ESP32-C3 |
|---|---|---|
| core, RAM | Cortex-M0+ 64 MHz, 144 KiB | RISC-V 160 MHz, 400 KiB |
| wire, whole screen | RGB444 21.6 ms, RGB565 28.8 ms (SPI 32 MHz) | RGB444 17.3 ms, RGB565 23.0 ms (SPI 40 MHz) |
| RGB565 full frame, 115200 bytes, beside LVGL (32 KiB or more) | no room with the application | fits; less room for Wi-Fi or BLE |
| I8 full frame, 57600 bytes | fits | fits |
| software expansion of a whole frame, estimate | 4.5 to 7.2 ms (5 to 8 cycles a pixel) | about 1.5 to 3 ms |
| limit of the frame rate | the wire: about 45 whole frames a second in RGB444 | the wire: about 55 a second |
| CPU freed by clut-dma, estimate | 21 to 33 % of the frame time in RGB444, 16 to 25 % in RGB565 | 9 to 17 % in RGB444, 7 to 13 % in RGB565 |

1. STM32G0B1: the strongest case. An I8 frame is the only full frame beside LVGL. Without a full frame, the application cannot keep the graph between updates.
2. On the STM32G0B1 the alternative is LVGL in RGB565 with partial buffers: each trace update renders the chart area again, layer by layer, the anti-aliased lines included. The cost is not measured; the expectation is tens of milliseconds per update.
3. With a plain index, a trace update draws the graph again from the samples: the traces of the scope scene take 6.7 ms on the Nucleo ("Rows and columns", 5), less where only the columns of the old trace are drawn again. The wire sets the frame rate.
4. ESP32-C3: a smaller margin. An RGB565 frame fits, so the RAM argument shrinks to the room left for Wi-Fi and BLE. The cost per update remains: indices drawn again against RGB layers drawn again with blending.
5. clut-dma frees 7 to 33 % of the CPU and lets the CPU sleep during a send. clut-dma does not change the frame rate: the wire sets the frame rate. Neither chip has clut-dma: a product on these chips uses the software path, and the software path is enough.
6. The RP2040 (264 KiB) and the RP2350 (520 KiB) hold an RGB565 frame beside LVGL. There the engine keeps the advantage in CPU per update, not in RAM.
7. A general fixed palette, such as RGB332, loses the anti-aliasing: the blends of two given colours are not in the palette. The CLUT made at build time holds the blends of each ink.

## Against a larger MCU: CH32V307, GW1NZ-LV1, STM32U575

Three ways to LVGL on an SPI LCD of 240 × 240. The prices are snapshots of LCSC and DigiKey listings, to check before use:

| part | 1 piece | volume | note |
|---|---|---|---|
| GW1NZ-LV1QN48C6/I5 | $5.56 | $3.90 at 100+ | QFN-48 |
| CH32V307VCT6 | $4.27 to $4.74 | $2.88 at 900+, $3.02 at 1800+ | LQFP-100; the snapshots differ |
| CH32V203C8T6 | $0.87 to $0.90 | $0.46 at 1000+ | too little SRAM for an I8 frame |
| STM32U575CIT6Q | $12.45 | $10.02 at 100+ | LQFP-48 |
| STM32U575CIU6Q | $13.96 | $5.12 at 1000+ | UFQFPN-48; no stock in the snapshot |
| STM32U575CIT6, DigiKey | | $9.79 at 10, $8.31 at 100 | |

The STM32U575: 786 KiB of SRAM (722 KiB with ECC on), DMA2D, Cortex-M33 at 160 MHz (ST's datasheet). The CH32V307's figures below are from memory, to check.

| | CH32V307 alone, the engine in software | CH32V307 + GW1NZ-LV1, the engine and the bridge | STM32U575, LVGL as standard |
|---|---|---|---|
| core | RV32IMAFC 144 MHz | the same | Cortex-M33 160 MHz, FPU |
| SRAM | up to 128 KiB, configured against flash | the same | 786 KiB |
| frame | I8, 57600 bytes | I8, 57600 bytes | RGB565, 115200 bytes, or two |
| RAM left beside LVGL (32 KiB or more) | about 38 KiB | about 38 KiB | hundreds of KiB |
| drawing | the engine: an index from an ink | the same | LVGL in RGB565; DMA2D for fills and images |
| LVGL features | restricted: no shadows, gradients or free transparency | the same | all; SquareLine and EEZ exports work as exported |
| text over a trace | the edge blends towards the background; the area drawn again on a change | the same | exact, by redrawing the layers; affordable on the STM32U575 |
| expansion at the send | software, about 2 to 3 ms a frame (estimate) | the FPGA, no CPU | none: RGB565 native |
| wire, whole frame | the MCU's SPI, RGB565 or RGB444 | the panel up to 62.5 MHz: about 15 ms | the MCU's SPI, RGB565; no RGB444 from DMA2D |
| chips | 1 | 2, and a 1.2 V core supply for the FPGA | 1 |
| toolchains; programming in production | 1; 1 | 2 (MounRiver, Gowin EDA); 2 | 1; 1 |
| chip cost at volume | about $3.0 | about $3.0 + $3.90 = $6.9, and a regulator | about $5.1 (UFQFPN, 1000+) to $10 (LQFP, 100+) |

1. The bridge as a product option loses: at volume an STM32U575 at about $5.1 costs less than the CH32V307 with the GW1NZ at about $6.9, with six times the SRAM, DMA2D, LVGL in full, and one chip.
2. The CH32V307 alone is the lowest cost: about $2 less than the STM32U575 in UFQFPN at volume, $5 to $7 less than the LQFP at 100. The restrictions of the engine are the price. For a cheap instrument a good trade: anti-aliased text and traces at no cost per pixel, fast trace updates, an expansion of a few milliseconds behind the wire.
3. On the STM32U575 the engine's case shrinks: a full RGB565 frame, DMA2D and a Cortex-M33 at 160 MHz make the redraw of the layers affordable.
4. The CH32V203 at $0.46 has too little SRAM for an I8 frame: 2 bpp, or I8 in partial mode without a frame owned by the application. The territory of minimal-ui.
5. The CH32V307 with the GW1NZ is a demonstrator of the IP, not a product: the display of an STM32U575 at the price of a CH32V307, if the 7000 gates of clut-dma sat inside the CH32V. The argument for integration, shown on real silicon. A separate bridge pays only where an FPGA is on the board already, such as the capture FPGA of an oscilloscope.
6. RAM on the CH32V307 is tight: 128 KiB leaves about 38 KiB beside a 240 × 240 I8 frame and LVGL; a 240 × 280 frame (67200 bytes) about 29 KiB; a 320 × 240 frame (76800 bytes) about 19 KiB.

The ranking for LVGL on an SPI LCD: the lowest cost, the CH32V307 alone with the engine in software; LVGL in full, the STM32U575; the demonstrator, the CH32V307 with the GW1NZ.

## The Rust ecosystem

The engine in Rust sits between embedded-graphics and the display driver. The crates below from crates.io, the versions and the download counts as found, all time; to check again before use.

| layer | crates to build on | the engine's part |
|---|---|---|
| drawing API | embedded-graphics 0.8.2, MIT or Apache-2.0, 3.36 million downloads: `DrawTarget`, primitives | an ink as the colour type (a CLUT index, anti-aliased or solid); a `DrawTarget` writing indices |
| frame | none: no crate offers an indexed frame with a CLUT | minimal-draw: frames of 4 or 8 bpp, the depth and the size constants at compile time; the CLUT computed by a `const fn` |
| shapes without anti-aliasing | the primitives of embedded-graphics; nano9_raster 0.1.0, MIT, lines, circles and ellipses in integers only | used as published |
| anti-aliased traces | none without `alloc` or floating point | Wu's line, the coverage written as an index of the trace's ink |
| anti-aliased text | incised-text 0.2.1, (MIT or Apache-2.0) and OFL-1.1: glyph atlases of 2 bpp for embedded-graphics, no_std, no allocation | glyphs of 2 bits, each coverage written as an index of the text's ink, made by minimal-ui-fonts; incised-text to study |
| charts | embedded-charts 0.4.0, MIT or Apache-2.0, on embedded-graphics; embedded-plots 0.2.0, LGPL-2.1, unchanged for years | a scope view of the engine's own, or embedded-charts drawing into the frame |
| display driver | mipidsi 0.10.0, MIT, 705000 downloads; the `display.rs` of minimal-ui, RGB444 included | the send: the expansion in software, a request to clut-dma, or the bridge of the Tang Nano 1K |
| widgets by LVGL | lvgl-rust 0.4.0+lvgl.9.6.0, MIT; oxivgl 0.9.2, MIT or Apache-2.0, ESP32 and SDL2 | the C draw unit under LVGL, called from Rust |
| widgets in Rust | buoyant 0.8.0-alpha, embedded-gui 0.2.7, mirui 0.61, rlvgl 0.2.8 (LVGL written again in Rust), qingui 0.2.0 | possible hosts of the frame; to study |
| widgets by Slint | slint 1.19.1: GPL-3.0-only, a royalty-free licence, or a commercial licence | outside the plan; the terms for embedded use to check |

Crates for instruments, new, a sign of the need: wavegraph-ui 0.2.0 (drawing traits and controls for instrument panels), fm1-graphics 0.2.1 (MIT, text and waveforms without allocation, for one device), denise-render 0.33.1 (MIT, a software rasterizer with alpha blending: the RGB way the engine avoids).

1. One engine for C and Rust: lvgl-rust and oxivgl bind LVGL 9, and the C draw unit of the plan works under a Rust application as well. The old crate `lvgl` 0.6.2 lags; the new bindings follow LVGL 9.6.
2. The gap is real: no crate offers an indexed frame with inks and a CLUT made at compile time, and no crate draws anti-aliased traces in integers without `alloc`.
3. Anti-aliased 2-bit text on embedded-graphics exists already in incised-text: to study before the text of the engine, in particular how the crate blends without knowing the background. minimal-ui-fonts stays the source of the glyphs.
4. Rust suits the plan: the CLUT at compile time needs no tool, a `const fn` computes the blends of each ink; the inks as types, so a widget drawing with the ink of another region fails to compile, as the field ids of minimal-ui.
5. The best-supported parts in Rust: the RP2040 and the RP2350 (rp-hal, embassy-rp), the ESP32-C3 (esp-hal), the STM32 parts (embassy-stm32). CH32V support exists, less mature. On the RP2040 the second core can do the expansion: the work of clut-dma, free; 264 KiB of SRAM leave room beside an I8 frame.

### The crate, proposed

One crate on embedded-graphics:

1. The ink as the colour type, and the `DrawTarget` writing indices.
2. The inks as types; the CLUT by `const fn`, RGB444 or RGB565; the regions.
3. Wu traces; glyphs of 2 bits.
4. The expansion in software, and the request to clut-dma or to the bridge.

A name of the family of minimal-ui: `minimal-draw`, the crate begun next to minimal-ui (`minimal-draw/src/ink.rs`). Nothing goes to crates.io or GitHub without the author's word (AGENTS.md).

## The test cases

Each LVGL test case is the adapted example, rendered twice: by LVGL's software renderer in RGB565 as the reference, and by the engine. A comparison with the original example shows what the adaptation loses.

1. LVGL examples (`examples/widgets/`): `chart_series` (two series, as the two-channel scope), `chart_cursor` (a cursor over a chart), `chart_ticks_labels` (text beside and over a graph). At the limits: `chart_area_gradient` and `chart_scatter` (fading points). Gauges: `scale_needles`, `scale_ticks`. In the chart examples the series are drawn by LVGL's chart, as LVGL lines: the engine's line callback draws Wu's line into the coverage field of the series' ink. The same Wu line serves the application's planes in the full-frame mode. Version 1: lines of width 1; the chart's points at whole pixels (`LV_USE_FLOAT` off); points below a pixel by a series of the application's own.
2. LVGL `demos/render`: a scene per primitive. The map of the features the engine draws and drops.
3. NanoVNA and tinySA: the screens drawn anew, no code taken (GPL-3.0, from the headers of `plot.c`). Both draw in cells of 64 × 32 pixels in RGB565, 4096 bytes. A bitmap of dirty cells, in two pages, marks the cells to draw. Each dirty cell is rebuilt from the background up: grid, traces, markers, text; no anti-aliasing. The comparison: the pixels drawn per marker move and per trace update, against bits cleared. NanoVNA's STM32F072 has 16 KiB of RAM: a full frame of the engine does not fit there.
4. pillScopePlus (Apache-2.0, STM32F401 Black Pill, colour LCD): a candidate base for the two-channel oscilloscope, ported to LVGL and the engine.

No open source instrument on LVGL was found. An LVGL forum thread asks for an oscilloscope widget, missing in LVGL. The engine with a graph owned by the application is such a widget.

## The port of minimal-ui to 4 and 8 bpp

The menus of minimal-ui and the primitives above, at 4 and 8 bits a pixel, through `minimal-draw`'s inks. The plan of the work; the design of each step discussed before its code.

### The way of working

One primitive at a time: add the primitive, measure it, show it, ask. Per step:

1. The design, discussed; the code after agreement.
2. The code, with a test against a per-pixel reference: in the whole frame and in strips, a strip of 1 row among them; the strips the same bytes as the whole frame.
3. Measured on the STM32G0 (C bench, FFI) and on the Sunton, at opt-level s and 3; the same fixed cases each time.
4. Shown on a panel: the Nucleo's ST7789 or the Sunton's GC9A01.
5. The figures in this plan; then the author's word.
6. A commit per step, after the author's word.

The earlier primitives measured again when the common layer changes: a step that slows another shows.

Each step measures the time, the RAM (the primitive's state, the frame), the stack (the high-water mark) and the flash, on the STM32G0 and the Sunton, at 8 and 4 bpp.

The comparison, agreed: LVGL (`~/src/lvgl`, the software renderer, RGB565) and TFT_eSPI (`~/src/TFT_eSPI`, the smooth graphics into a `TFT_eSprite` of 16 bpp, the background colour given, no pixel read back), each for the shapes it has: the line and the polyline (`drawWideLine`, `drawWedgeLine`), the arc (`drawSmoothArc`), the rounded box (`fillSmoothRoundRect`, `drawSmoothRoundRect`). The same shapes and sizes, into a frame in RAM, the send left out; the same board, clock and opt-level; the time, the RAM with the heap, the stack and the flash. TFT_eSPI built with arduino-cli: `esp32:esp32` for the Sunton, `STMicroelectronics:stm32` for the Nucleo. Reference and bench only: no code of either copied.

### The order

1. The drawing layer: the primitives write through an ink, at 4 and 8 bpp. Shown: the primitives above, redrawn at both depths.
2. Text: the glyphs of minimal-ui's fonts, 2 bits, as the levels 1 to 3 of an ink.
3. The arc: the dial's arc as a primitive of its own, centre, radii, the two angles, an ink.
4. The menu: minimal-ui generic over the depth, its forms and items on the new layer at 4 and 8 bpp; the rounded box for the buttons, filled with the focus, a frame without ("Step 4, the menu, agreed").
5. The send at 4 bpp by clut-dma: in clut-dma's own sessions (Open 4).

Later, each its own step: icons and images; the arc dragged to change a value; the wheel on the round panel.

Lines and graphs in the menu, agreed, for the step after the menu: an item, `Item::Picture { x, y, w, h, id }`, and a method of `App`, `draw(&mut self, id, frame)`, empty by default, as the text and the icons reach the state. The region tells the menu the strips to call it for and the rows to draw again when the picture alone changes. The items drawn in their order, the last write winning between inks: the items after the picture over the graph, the graph over the items before it. A picture drawn again: in each strip of its region the background, then every item overlapping the region, in order; the others skipped.

### Step 1, the drawing layer, proposed

Today the primitives write a byte a pixel, `pair << 4 | level`, and keep the higher level. The proposal:

1. The primitives take an `Ink` (`minimal-draw`) instead of a pair. Their scans unchanged: each still yields runs of levels 1, 2 and 3.
2. The writes through five helpers, generic over the depth, `BPP` 4 or 8 at compile time: a run at level 3 (`fill`), a run at level 1 or 2 (`raise`), the same two down a column (`vfill`, `vraise`), and a pixel (`put`). At 8 bpp `fill` a memset of the ink's index. At 4 bpp the two half bytes at the ends of the run, a memset of the doubled index between. `raise` through `Ink::index` a pixel.
3. The overlap rule of `minimal-draw` (Agreed 5): between inks the last write wins; within an ink the higher level. Today any pixel keeps the higher level, whatever the pair. The frames therefore differ where two shapes of different inks overlap at their edges; elsewhere the same pixels, the indices relabelled.
4. The tests: the per-pixel references unchanged; the frames compared with the references through the ink; at 8 bpp the frames of the old byte format, relabelled, where no two shapes overlap.
5. The strip: as today, the buffer, its row length and its height; a strip lower on the screen by coordinates moved up. At 4 bpp the row length in bytes, half the width.
6. The send for the show: the rows expanded through the CLUT in software, 16 entries at 4 bpp, 256 at 8 bpp, to RGB565 or RGB444.
7. Measured: every primitive's bench at 8 bpp against its figures above, and at 4 bpp.

Questions for the discussion:

a. One crate or two: the primitives moved into `minimal-draw`, or `primitives` depending on `minimal-draw` for the writes.
b. The overlap rule of point 3 for the primitives too.
c. `raise` at 4 bpp: a read, a change of half a byte, a write, a pixel. Runs of levels 1 and 2 are short; the cost to measure.
d. The panel for the show: the Nucleo's ST7789 (240 × 240, a frame of 57.6 KB at 8 bpp, 28.8 KB at 4 bpp), the Sunton, or both.
e. The CLUT of the show at 4 bpp: 16 entries, the background and four anti-aliased inks (1 + 4 × 3 = 13), three left.

Agreed, the author: a, one crate, the primitives moved into `minimal-draw`; b, the overlap rule of point 3 for the primitives too; d, the show on both panels; e, the CLUT of the show as above. c: the prototypes below, for the discussion.

The writes, proposed, in `minimal-draw`'s `ink.rs` beside `put` and `put_level`. `x`, `a` and `b` in pixels; the left pixel of a byte in its high half (Open 4). Clipped to the row, `row.len() · 8 / BPP` pixels: at 4 bpp an odd width's last half byte is the row's padding.

```rust
/// Pixels a..=b of `row` at level 3 in `ink`: its index set, the last
/// write winning. At 8 bpp a memset; at 4 bpp the half bytes at the ends,
/// a memset of the index doubled (i << 4 | i) between.
pub fn fill<const BPP: u32>(row: &mut [u8], a: i32, b: i32, ink: &Ink);

/// Pixels a..=b of `row` at `level`, 1 or 2, in `ink`: each through
/// `Ink::index(level, old)`. The new index the same for the whole run, the
/// check against the old one a pixel: a read, at 4 bpp a mask and a shift,
/// a compare, a write.
pub fn raise<const BPP: u32>(row: &mut [u8], a: i32, b: i32, level: u8, ink: &Ink);

/// Rows a..=b of column `x` in `buf`, rows of `stride` bytes, at level 3.
pub fn vfill<const BPP: u32>(buf: &mut [u8], stride: usize, x: i32, a: i32, b: i32, ink: &Ink);

/// Rows a..=b of column `x` at `level`, 1 or 2.
pub fn vraise<const BPP: u32>(buf: &mut [u8], stride: usize, x: i32, a: i32, b: i32, level: u8, ink: &Ink);

/// Pixel `x` of `row` at `level`, 1 to 3 (exists).
pub fn put_level<const BPP: u32>(row: &mut [u8], x: i32, level: u8, ink: &Ink);
```

The author: at 4 bpp two pixels in one byte read and written once. `fill` and `raise` in three parts: the run's first pixel alone when odd (the low half of its byte); then the whole bytes, both halves decided from one read, one write; the last pixel alone when even (the high half). `raise` per whole byte: the old byte read, each half checked against the ink (`Ink::index`: the new index of the run, kept where the old half is the same ink at a higher level), the byte written once. `fill`'s whole bytes a memset already. `vfill` and `vraise` touch one half a byte, the column's: no byte shared.

The depth a property of the frame (the author). The frame's type carries `BPP`; the writes its methods; a primitive draws into a frame of either depth, compiled once per depth used, no cost at run time:

```rust
impl<const BPP: u32, const W: usize, const H: usize> Frame<'_, BPP, W, H> {
    pub fn fill(&mut self, y: i32, a: i32, b: i32, ink: &Ink);
    pub fn raise(&mut self, y: i32, a: i32, b: i32, level: u8, ink: &Ink);
    pub fn vfill(&mut self, x: i32, a: i32, b: i32, ink: &Ink);
    pub fn vraise(&mut self, x: i32, a: i32, b: i32, level: u8, ink: &Ink);
    pub fn put_level(&mut self, x: i32, y: i32, level: u8, ink: &Ink);
}

impl Line {
    pub fn rows<const BPP: u32, const W: usize, const H: usize>(&self, f: &mut Frame<'_, BPP, W, H>, ink: &Ink);
}
```

Agreed, the author: the frame's size and depth constants at compile time, `Frame<BPP, W, H>`; no `Strip` of a size at run time. The methods above on `Frame`; the primitives take a `Frame<BPP, W, H>`, compiled once per frame type used, one or two in an application. A strip a `Frame` too, `H` its rows; proposed: its first row on the screen, `y0`, a field at run time (0 for a whole screen), the primitives' coordinates on the screen; the last strip as high as the others, its rows below the screen drawn and not sent.

### Step 0, the writes, measured

`minimal-draw`'s writes on `Frame<BPP, W, H>`: `fill`, `raise`, `vfill`, `vraise`, `put_level`, the strip's `y0`; tested against `put_level` pixel by pixel (`raise` over every byte value, every run of either parity), the strips against a whole frame. The bench: `primitives/bench/ink_cases.rs`, a frame of 240 × 240, on the Nucleo (`bench/nucleo/run_ink.sh`, TIM2 cycles, the best of 3) and on the Sunton (key `w`, µs, at 160 MHz). The short runs: 1, 2, 3, 16 and 17 pixels in turn, either parity, 38,880 pixels a frame.

| case | G0 `s` | G0 opt 3 | C3 `s` | C3 opt 3 |
|---|---|---|---|---|
| fill, whole rows, 8 / 4 bpp | 1.33 / 0.81 | 1.06 / 0.53 | 0.8 / 0.5 | 0.4 / 0.2 |
| fill, short runs, 8 / 4 | 11.7 / 13.1 | 10.8 / 12.6 | 8.8 / 8.9 | 8.4 / 8.3 |
| raise, short runs, 8 / 4 | 17.6 / 20.2 | 24.9 / 25.4 | 14.1 / 14.9 | 13.7 / 13.0 |
| raise, short, the pixels kept, 8 / 4 | 15.6 / 19.5 | 22.7 / 25.3 | 15.1 / 15.2 | 12.7 / 14.0 |
| raise today (`pair << 4 \| level`), short | 16.2 | 19.8 | 12.8 | 13.1 |
| raise, whole rows, 8 / 4 | 14.0 / 12.5 | 14.5 / 11.0 | 10.0 / 9.5 | 9.0 / 8.0 |
| raise today, whole rows | 11.0 | 7.9 | 9.0 | 9.0 |
| vfill, 8 / 4 | 7.0 / 11.1 | 5.9 / 9.3 | 7.0 / 11.0 | 6.9 / 11.0 |
| vraise, 8 / 4 | 16.0 / 20.1 | 13.0 / 15.6 | 11.0 / 13.0 | 11.0 / 14.0 |
| the short runs into a strip far off: nothing drawn, 8 / 4 | 5.1 / 5.4 | 3.1 / 2.9 | 2.9 / 2.7 | 2.4 / 2.1 |
| the frame through the CLUT to RGB565, 8 / 4 | 14.2 / 11.7 | 11.5 / 10.6 | 12.1 / 9.6 | 13.0 / 8.5 |
| the frame through the CLUT to RGB444, 8 / 4 | 17.2 / 17.2 | 16.4 / 18.0 | 10.6 / 12.1 | 11.5 / 12.0 |

Cycles a pixel, the call's cost subtracted; the short runs include the loop that makes them.

1. The fills: 4 bpp halves a whole row's memset. A short run costs its ends: at 4 bpp the half bytes; both depths about the same.
2. The raise against today's: short runs 1.08× on the G0 at `s`, 1.26× at opt 3, 1.04 to 1.10× on the C3. The ink's test, a subtraction and a compare against the level's distance, costs about as much as today's mask and compare; the rest is the clip and the row's place a run. The edges of the primitives are short runs: this is the case that counts.
3. The columns at 4 bpp: a read, a mask and a write a pixel; 1.25 to 1.6× the 8 bpp column. The first version tested the pixel's half at every pixel: 36 cycles a pixel on the G0 at `s`; a loop per half, 20.
4. A strip that a shape misses: 2 to 5 cycles for each pixel of the runs passed over, the clip of a row a run. A primitive drawn into each strip skips the rows outside the strip before its runs (the primitive's own work, steps 1 on).
5. The expansion of a whole frame: 9.5 to 16.2 ms on the G0, 3.1 to 4.7 ms on the C3. At 4 bpp to RGB565 a little faster than at 8 bpp: half the bytes read.
6. The RAM: a frame 12 bytes (the buffer's reference and `y0`), an ink 2 bytes, besides the buffer: 57,600 bytes at 8 bpp, 28,800 at 4 bpp, 240 × 240. The stack: the G0's whole bench 632 bytes; each write on the C3 under 80 bytes, the painted margin.
7. The flash, each case's function, the writes inlined, G0 at `s`: a whole-row fill 26 bytes; the short runs, fill 132 and 208 bytes (8 and 4 bpp), raise 136 and 236, today's raise 160; vfill 48 and 100, vraise 68 and 136. At opt 3 2 to 4 times more (the 8 bpp column fill unrolled, 1,848 bytes).

### The menu that draws almost nothing, measured

The author: does an empty menu cost? minimal-ui today, 2 bpp, on the Nucleo (ST7789, RGB444, SPI1 32 MHz, DMA): `boards/stm32g0` with the feature `empty`, key `e`, a form of one small button (`check()` needs a field the cursor can take), no status row.

| a full refresh | with the send | the computation alone (`blocking,nospi`) |
|---|---|---|
| the demo's main form | 42.3 ms | 40.7 ms |
| one small button | 34.1 ms | 32.0 ms |

The send alone, a whole screen: 21.75 ms. The items cost about 8 ms; the screen itself 32 ms, by estimate the bitmap cleared and 57,600 pixels expanded to RGB444 in software, tile row by tile row (the split not measured). A focus move on the almost empty form: 7.0 ms. The stack: 2,640 to 2,716 bytes in all, the menu's 864 to 940. An empty screen costs what its pixels cost: the expansion, then the send, not the menu.

### Step 1, the rounded box, measured

`minimal-draw/src/rbox.rs`: the box and the frame of `primitives::rbox`, the corner table unchanged, the rows through an ink into a `Frame<BPP, W, H>`, a strip's rows alone; a row's slice fetched once a scan line, the runs clipped once (`fill_span`, `raise_span`, `runs` in `ink.rs`). Tested at 4 and 8 bpp against `direct` pixel by pixel, 3,000 boxes and frames; strips of 1, 5 and 16 rows the same bytes as the whole frame. The test of boxes over each other changed with the rule of the inks: between inks the last write wins (before, the higher level, whatever the colour). `primitives::rbox` kept, the baseline.

The bench: the cases of `bench/nucleo/rbox2_bench.c` and the Sunton's key `x`, the same coordinates; the primitives' box, minimal-draw's at 8 bpp and at 4 bpp in one firmware; the stack painted below the call before each case. µs:

| case | G0 `s`: old / 8 / 4 | G0 opt 3 | C3 `s` | C3 opt 3 |
|---|---|---|---|---|
| button 224 × 32, r 8 | 266 / 269 / 287 | 246 / 260 / 279 | 59.9 / 61.2 / 68.8 | 51.8 / 50.1 / 59.3 |
| pill, r 16 | 343 / 348 / 442 | 310 / 334 / 434 | 80.9 / 85.7 / 101.8 | 63.7 / 64.3 / 83.4 |
| panel 200 × 120, r 16 | 816 / 827 / 838 | 770 / 811 / 819 | 191.3 / 194.2 / 200.0 | 176.1 / 171.2 / 179.9 |
| plain box | 192 / 195 / 143 | 188 / 194 / 141 | 38.8 / 38.2 / 37.9 | 39.5 / 37.6 / 37.2 |
| frame, 2 thick | 391 / 373 / 498 | 288 / 309 / 425 | 98.4 / 98.9 / 123.3 | 54.2 / 57.4 / 84.3 |
| frame, 1 thick | 364 / 349 / 447 | 259 / 291 / 363 | 91.4 / 91.2 / 111.2 | 48.3 / 50.3 / 72.5 |
| focus move: clear, frame, fill | 1,007 / 989 / 997 | 882 / 920 / 920 | 219.2 / 221.7 / 245.5 | 168.1 / 171.8 / 197.4 |
| stack, a box / a frame, bytes | 260–316 / 356–396 | 332–412 / 372–452 | 160–232 / 260–296 | 140–216 / 200–248 |

The stack: from the call of the C harness on the G0, the dispatch's frames included; on the C3 below the bench's call, 16 bytes of margin. The table at run time, radius 8: 1 µs more on the C3, 18 µs on the G0; `Corner<255>` at run time, the bound: 543 µs and 1.8 KB of stack on the G0, 167 µs on the C3.

1. 8 bpp against today's: within 1 to 5 %, either way; the frames on the G0 at `s` 5 % faster.
2. 4 bpp: the plain box 25 % faster on the G0 (half the bytes); the corners and the frames 7 to 45 % slower: their runs short, the half bytes at the ends. The focus move, its clear the bulk, the same.
3. The RAM: `RoundBox` 24 bytes (x, y, w, h, the table's reference), `RoundFrame` two of them; `Corner<r>` 3r + 1 bytes, a `static` in flash: the button's 25 bytes, the pill's and the panel's 49.
4. The flash: `RoundBox::rows` 484 bytes at 8 bpp and 584 at 4 bpp in the STM32G0 firmware (`s`); 0.9 to 1.4 KB on the C3. `RoundFrame::rows` 1.3 to 1.5 KB on the G0 at `s`, 2 to 3 KB on the C3. `Corner::new` none with the tables `static`.

The comparison, the same boxes, into a buffer in RAM, the send left out; µs:

| case | minimal-draw 8 / 4 bpp | LVGL 9.6, RGB565 | TFT_eSPI 2.5.44, 16 bpp / 8 bpp |
|---|---|---|---|
| G0, button r 8 | 269 / 287 | 1,218 | 2,273 / 1,169 |
| G0, pill r 16 | 348 / 442 | 1,651 | 2,237 / 1,314 |
| G0, panel r 16 | 827 / 838 | 2,580 | 7,566 / 3,470 |
| G0, plain box | 195 / 143 | 273 | 2,231 / 918 |
| G0, frame 2 thick | 373 / 498 | 1,882 | 539 / 472 |
| G0, frame 1 thick | 349 / 447 | 1,920 | 402 / 410 |
| G0, focus move | 989 / 997 | 2,998 | 7,871 / 3,701 |
| C3, button r 8 | 61.2 / 68.8 | 698.5 | 436.8 / 100.3 |
| C3, pill r 16 | 85.7 / 101.8 | 819.5 | 749.6 / 140.0 |
| C3, panel r 16 | 194.2 / 200.0 | 1,364.3 | 861.0 / 227.3 |
| C3, plain box | 38.2 / 37.9 | 106.6 | 83.8 / 38.2 |
| C3, frame 2 thick | 98.9 / 123.3 | 1,023.6 | 110.4 / 92.3 |
| C3, frame 1 thick | 91.2 / 111.2 | 1,034.0 | 107.2 / 90.0 |
| C3, focus move | 221.7 / 245.5 | 1,540.8 | 721.5 / 272.3 |
| stack | 0.2–0.4 KB | about 3 KB | not measured |
| RAM besides the buffer | 24 bytes a box, 25 to 49 bytes a table | the heap about 4 KB, a buffer of 24 rows 11.5 KB | the sprite on the heap: 115.2 KB at 16 bpp, 57.6 KB at 8 bpp |
| flash, the box's code | 0.5 to 1.5 KB | the draw path about 6 KB (`lv_draw_rect`, `lv_draw_sw_fill`, `_border`, the blend, `circ_calc_aa4`), of 120 KB of LVGL | about 4 KB on the C3 (`fillSmoothRoundRect`, `drawSmoothRoundRect`, the sprite's fills and pixels, `sqrt_fraction`, the blend) |

minimal-draw at `s` (G0) and as measured above (C3, `s`); LVGL and TFT_eSPI at `-Os`.

5. LVGL: as an application draws a button, objects without the theme's style rendered by `lv_refr_now`, partial mode, 24 rows (`primitives/bench/lvgl/`: `run.sh` on the Nucleo, `sunton/` by arduino-cli); the area rendered with the object shown less the same area with the object hidden: the background's own cost out, LVGL's pipeline in. The rounded shapes 3 to 5.5 times minimal-draw's time at 8 bpp on the G0, 7 to 11 times on the C3; the plain box 1.4 and 2.8 times.
6. TFT_eSPI: `fillSmoothRoundRect`, `drawSmoothRoundRect` and `fillRect` into a `TFT_eSprite` of 240 × 240, the background colour given, no pixel read back (`primitives/bench/tft_espi/rbox/`, arduino-cli, the esp32 core 3.3.12 and the STM32 core 3.0.0; the STM32 core defines `ltoa` but declares it in no header: a declaration forced in, `tft_espi/stm32/ltoa.h`, TFT_eSPI unchanged). The shapes checked by the lit pixels' bounding box, the same as minimal-draw's boxes; `drawSmoothRoundRect`'s box `w + 1` by `h + 1`, so 223 × 31 for 224 × 32. Its 8 bpp a sprite of RGB332, not a CLUT: the blends in RGB565, then cut to 8 bits. The filled boxes 4 to 9 times minimal-draw's time at 8 bpp on the G0, 1.2 to 9 times on the C3; its frames 1.15 to 1.45 times on the G0, 0.93 to 1.2 times on the C3.
7. The show: a panel, a button filled and one a frame on it, a pill below, each ink blended towards its own background in the CLUT (13 of 16 entries). The Sunton (key `x`): drawn in 0.6 ms at 8 bpp, 0.72 ms at 4 bpp, sent in 24 ms; at 4 bpp in strips of 16 rows the same bytes as the whole frame. The Nucleo (`boards/stm32g0`, the feature `draw` (then `rbox`), key `b`): drawn in 2.56 ms at 8 bpp, 2.36 ms at 4 bpp; expanded and sent in 90 ms by a plain expander of the show, a pixel at a time, not the bench's.

### Step 2, the thick line, measured

`minimal-draw/src/line.rs`: the line of `primitives::line`, its ends square, the edges, the bounds and the exact incremental division unchanged; the colour an ink, `Line::new(ax2, ay2, bx2, by2, w)` without a pair; `rows`, `cols` and `draw` into a `Frame<BPP, W, H>`. The rows through `runs`, the columns through `vfill` and `vraise`. In a strip: the rows its rows alone; the columns clipped to its rows; a strip the line misses across, no scan line visited. Murphy's walk stays in `primitives`, a reference. Tested at 4 and 8 bpp, rows, columns and `draw`, against `direct` pixel by pixel, 3,025 lines; in strips of 1, 5 and 16 rows the same bytes as the whole frame; lines over each other by the rule of the inks; the levels against the area as before. On both boards the levels of minimal-draw's frames at 8 bpp the same as the primitives' (a checksum of the levels).

The bench: a line of 100 pixels from the centre at 0°, 30°, 45° and 70°, widths 2, 8 and 16, by `draw`; the line at 70°, width 8, in strips of 16 rows; the fan of 24 lines, widths 1 to 12 (`bench/nucleo/run_line2.sh`, the Sunton's key `y`). µs, the primitives' / 8 bpp / 4 bpp:

| case | G0 `s` | G0 opt 3 | C3 `s` | C3 opt 3 |
|---|---|---|---|---|
| 0°, w 2 | 126 / 125 / 150 | 107 / 120 / 120 | 32.9 / 32.9 / 33.9 | 25.3 / 28.2 / 29.2 |
| 0°, w 16 | 296 / 291 / 379 | 249 / 303 / 323 | 70.8 / 73.1 / 84.3 | 55.3 / 60.4 / 71.3 |
| 30°, w 2 | 578 / 569 / 814 | 467 / 621 / 700 | 124.5 / 131.7 / 177.0 | 90.2 / 98.9 / 149.2 |
| 30°, w 8 | 731 / 711 / 941 | 556 / 727 / 799 | 174.8 / 178.6 / 213.9 | 136.4 / 142.6 / 180.4 |
| 45°, w 2 | 704 / 684 / 869 | 494 / 590 / 687 | 153.2 / 150.9 / 200.1 | 104.5 / 109.1 / 159.3 |
| 45°, w 16 | 1,021 / 1,004 / 1,336 | 824 / 1,051 / 1,126 | 226.0 / 235.5 / 312.6 | 172.2 / 188.5 / 262.4 |
| 70°, w 2 | 502 / 532 / 679 | 404 / 501 / 539 | 111.3 / 126.9 / 160.4 | 91.8 / 108.3 / 130.3 |
| 70°, w 16 | 982 / 880 / 1,154 | 1,023 / 859 / 978 | 240.8 / 224.8 / 321.9 | 194.8 / 205.9 / 271.4 |
| 70°, w 8, whole | 709 / 683 / 884 | 670 / 656 / 728 | 166.9 / 169.1 / 229.6 | 136.2 / 150.3 / 190.7 |
| 70°, w 8, strips of 16, `draw` by columns | – / 3,113 / 3,363 | – / 2,115 / 2,329 | – / 677.2 / 751.3 | – / 488.1 / 555.5 |
| 70°, w 8, strips of 16, `draw` by the rule | – / 1,269 / 1,621 | – / 992 / 1,340 | – / 278.1 / 356.5 | – / 196.7 / 289.2 |
| 70°, w 8, strips of 16, `rows` | 1,061 (whole) / 1,270 / 1,613 | 785 / 909 / 1,293 | 244.0 / 276.9 / 351.3 | 179.2 / 201.7 / 275.1 |
| the fan of 24 | 13,054 / 12,653 / 16,536 | 10,828 / 12,650 / 13,902 | 2,867 / 2,949 / 3,767 | 2,205 / 2,405 / 3,108 |
| stack, bytes | 680–688 / 648–728 / 648–704 | 728 / 664–728 / 648–720 | 456 / 488–520 / 488–520 | 484 / 420–516 / 452–852 |

The other cases in `bench/nucleo/run_line2.sh`'s and the Sunton's output; the G0 in cycles there.

8. 8 bpp against today's: at `s`, the boards' setting, 0.90 to 1.06 times on the G0, 0.93 to 1.14 on the C3. At opt 3 0.84 to 1.33 times on the G0 (30°, w 2: 621 against 467 µs), 1.02 to 1.18 on the C3: the code inlined differently, not the work.
9. 4 bpp against 8 bpp: 1.20 to 1.43 times on the G0 at `s`, 1.03 to 1.43 on the C3. The slanted lines pay the most: their runs short, a half byte at each end; the steep ones by columns, a half byte a pixel.
10. A steep line in strips by `draw`, by columns: 4.6 times the whole frame on the G0, 4.0 on the C3. Every strip the line crosses scans all the line's columns, the bounds stepped for each, to write the strip's few rows. By rows in strips: 1.9 times the whole frame on the G0, 1.6 on the C3, the pair's setup again in each strip. Agreed, the author: `draw` by columns only where the line is steep and the frame holds all its rows; else by rows, one compare. Measured again: in strips 2.5 times faster on the G0, 2.1 to 2.4 on the C3, the same as by rows; on the whole frame no change; `Line::draw` 40 bytes more. The stack of the strip case at `s` on the G0, 1,088 bytes: the bench's function, both scans inlined.
11. The stack: 650 to 730 bytes on the G0, 490 to 520 on the C3 (the strip case by rows at opt 3 on the C3, 852, the bench's function). The RAM: `Line` 88 bytes, the primitives' 92. The flash: `Line::draw` with its pairs and column runs about 3.4 KB at 8 bpp and 3.9 KB at 4 bpp on the G0 at `s`; 4 to 5 KB on the C3. The primitives' rows and columns 3.2 KB.

The comparison, the same lines, into a buffer in RAM, the send left out; µs, at `s` and `-Os`:

| case | minimal-draw 8 / 4 bpp | LVGL 9.6, RGB565 | TFT_eSPI 2.5.44, 16 / 8 bpp |
|---|---|---|---|
| G0, 0°, w 2 | 125 / 150 | 435 | 19,754 / 19,860 |
| G0, 30°, w 8 | 711 / 941 | 3,104 | 85,095 / 85,423 |
| G0, 45°, w 2 | 684 / 869 | 2,619 | 38,327 / 38,451 |
| G0, 70°, w 16 | 880 / 1,154 | 4,720 | 158,079 / 158,738 |
| G0, the fan of 24 | 12,653 / 16,536 | 150,068 | 1,303,860 / 1,308,638 |
| C3, 0°, w 2 | 32.9 / 33.9 | 315.6 | 5,508 / 5,524 |
| C3, 30°, w 8 | 178.6 / 213.9 | 1,569.5 | 23,795 / 23,843 |
| C3, 45°, w 2 | 150.9 / 200.1 | 1,026.6 | 10,747 / 10,765 |
| C3, 70°, w 16 | 224.8 / 321.9 | 1,962.5 | 44,309 / 44,406 |
| C3, the fan of 24 | 2,949 / 3,767 | 81,332 | 362,854 / 363,553 |
| stack | 0.5–0.7 KB | about 2.9 KB | not measured |
| RAM besides the buffer | 88 bytes a line | the heap about 10 KB with the 36 objects; a buffer of 24 rows 11.5 KB | the sprite: 115.2 KB at 16 bpp, 57.6 KB at 8 bpp |
| flash, the line's code | 3.4 to 5 KB | `lv_draw_sw_line` 1.6 KB, the masks and the blends besides, of 120 KB of LVGL | `drawWedgeLine` 1.1 KB, `wedgeLineDistance` 0.3 KB, `sqrtf` 0.4 KB, the soft float |

12. LVGL: `lv_line` objects without the theme's style, the ends flat (`line_rounded` off), as the rounded box: the area with the line shown less the same area hidden (`primitives/bench/lvgl/line.c`, `run.sh -Os line` on the Nucleo, `sunton/` with `-DLINE`). Its points whole pixels: minimal-draw's doubled coordinates halved, a line at most a half pixel off. 1.5 to 6 times minimal-draw's time at 8 bpp on the G0, 4.3 to 9.6 times on the C3; the fan 12 and 28 times, all 24 lines' masks applied in every band of 24 rows of the fan's area. Its horizontal lines cost the same at every width, 435 µs on the G0: a filled rectangle, the time the setup's.
13. TFT_eSPI: `drawWideLine` into a sprite, the background colour given (`primitives/bench/tft_espi/line/`). Its ends round, a half width longer at each end than minimal-draw's; the lit pixels and their box checked, 309 for the horizontal line of width 2. Single-precision float, in software on both boards: a distance, a `sqrtf` and a division for every pixel visited, a band along the line (`drawWedgeLine`: each row from the first covered pixel of the row before to the first uncovered pixel after the covered ones), not the whole box: 56 to 480 times minimal-draw's time, the fan about 100 times.
14. The show: the fan in three inks over black, white, blue and orange. The Sunton (key `y`): drawn in 3.3 ms at 8 bpp, 4.2 ms at 4 bpp, in strips of 16 rows 9.6 ms (11.9 ms by columns before the rule of point 10), the same bytes as the whole frame; sent in 24 ms. The Nucleo (`boards/stm32g0`, the feature `draw`, key `l`): drawn in 17.6 ms at 8 bpp, 18.4 ms at 4 bpp; expanded and sent in 87 ms by the show's plain expander.

### TFT_eSPI straight to the panel, measured

TFT_eSPI needs no buffer: each call writes to the panel. The cases of steps 1 and 2 drawn so, RGB565, the background colour given (no MISO on either panel); the time the drawing and the send together, the SPI blocking (`primitives/bench/tft_espi/rbox`, `line`, `direct()`). The same pins and clocks as the boards' firmware: the Nucleo's ST7789 on SPI1 at 32 MHz, the Sunton's GC9A01 on SPI2 at 40 MHz.

TFT_eSPI 2.5.44 on the newest cores, as built:

- The Nucleo, the STM32 core 3.0.0: TFT_eSPI chooses its STM32 driver by `#if defined (STM32)`; the core defines `STM32G0xx`, not `STM32`. Without it, the generic driver: a `SPIClass::transfer16` a pixel, a fill of 224 × 32 in 37,956 µs, the bus 3,593 µs. With `-DSTM32`, as TFT_eSPI's own STM32 setups: the driver writes SPI1's registers, but the core's `SPI.begin()` leaves SPI1 off while the settings are its defaults; the first command waits forever. One `SPI` transfer in the sketch before `tft.init()` sets SPI1 up: the fill in 5,133 µs. No DMA on the G0 in TFT_eSPI. The STM32 core 2.7.1 the same.
- The Sunton, the ESP32 core 3.3.12: `tft.init()` waits forever at the first command, the cause not found. The core 2.0.17: a store fault at 0x10: the driver's port `SPI2_HOST`, 1, and the core's `REG_SPI_BASE(1)` 0 (`soc.h`). Built with the core 2.0.17 (in `~/.arduino15-tft`, the cores of `~/.arduino15` untouched) and a copy of TFT_eSPI with `SPI_PORT` 2, one line of `Processors/TFT_eSPI_ESP32_C3.h`.

µs, the panel; minimal-draw computed: the measured drawing at 8 bpp (`s`) and the rows the shape covers, whole rows of 240 pixels, expanded through the CLUT (step 0's cycles a pixel) and sent in RGB565 at the bus's rate, one after the other: 173 µs a row on the G0, 114 µs on the C3. The send alone 120 and 96 µs a row: the bound, were the drawing and the expansion to overlap it. The boards' shows today: the frame drawn whole, then expanded a row at a time into a DMA bus of two buffers in ping-pong, the expansion of a row while the other buffer goes out; strips drawn while DMA sends not built.

| case | rows | G0: TFT_eSPI / minimal-draw | C3: TFT_eSPI / minimal-draw |
|---|---|---|---|
| button r 8 | 32 | 5,938 / 5,813 | 3,434 / 3,714 |
| pill r 16 | 32 | 6,345 / 5,892 | 3,660 / 3,738 |
| panel r 16 | 120 | 18,440 / 21,617 | 10,621 / 13,892 |
| plain box | 32 | 5,167 / 5,739 | 2,986 / 3,691 |
| frame, 2 thick | 32 | 1,837 / 5,917 | 1,154 / 3,752 |
| frame, 1 thick | 32 | 1,288 / 5,893 | 861 / 3,744 |
| focus move | 72 | 19,379 / 13,463 | 11,281 / 8,441 |
| line 0°, w 2 | 3 | 19,930 / 645 | 7,300 / 375 |
| line 0°, w 16 | 17 | 123,789 / 3,236 | 45,490 / 2,014 |
| line 30°, w 2 | 53 | 35,126 / 9,751 | 10,407 / 6,182 |
| line 30°, w 8 | 59 | 85,911 / 10,933 | 26,985 / 6,913 |
| line 45°, w 2 | 73 | 38,848 / 13,331 | 11,852 / 8,484 |
| line 45°, w 16 | 87 | 150,806 / 16,077 | 49,100 / 10,167 |
| line 70°, w 2 | 97 | 34,919 / 17,337 | 10,276 / 11,199 |
| line 70°, w 16 | 111 | 159,859 / 20,111 | 51,099 / 12,895 |
| the fan of 24 | 228 | 1,319,218 / 52,154 | 408,639 / 28,975 |

15. The filled boxes: the same within 10 to 25 %, either way. Both send each pixel of the shape's rows once; TFT_eSPI only the box's 224 columns, minimal-draw the whole rows. The focus move: TFT_eSPI 1.3 to 1.4 times, its pixels sent three times (the clear, the frame, the fill).
16. The frames: TFT_eSPI 3.2 to 4.6 times faster. It sends the outline alone, a window a run; minimal-draw the 32 whole rows. A send of the strip's changed columns alone would narrow it; a frame spans the width, so whole rows stay for a frame.
17. The lines: TFT_eSPI 2 to 38 times slower on the G0, 0.9 to 23 times on the C3. Its float distance a visited pixel, a band along the line, costs the same as into a sprite (step 2, point 13); the panel adds the anti-aliased pixels' windows: on the GC9A01 every pixel through `drawPixel`, 13 bytes. The thin steep line on the C3, 70° w 2: TFT_eSPI 0.9 times, minimal-draw sends 97 whole rows for 303 pixels.
18. The RAM: TFT_eSPI none for the frame; minimal-draw a strip, 240 bytes a row at 8 bpp. The CPU: TFT_eSPI waits on the bus for every pixel. minimal-draw writes RAM alone; the send is the application's: in the boards' shows by DMA in ping-pong, a row expanded while the other buffer goes out. A strip drawn while DMA sends the last one is possible, not built.
19. The sprite cases measured again alongside: the Nucleo within 0.1 to 2 % of steps 1 and 2. The Sunton at 16 bpp: with the core 3.3.12 the rounded boxes 6 to 11 % faster than in step 1; with the core 2.0.17 the rounded boxes 9 to 23 % faster, the plain box and the frames 5 to 12 % slower, the lines 11 % faster (30°, w 8: 21,077 µs against 23,795); at 8 bpp within 4 %. The build, not the work: the figures of steps 1 and 2 stand.

### Step 3, the slab, measured

`minimal-draw/src/slab.rs`: the slab of `primitives::slab`, the colour an ink, `Slab::new(ax2, ay2, bx2, by2, w, cut)` and `Slab::line` without a pair. The sides `Line`'s pair of edges, shared (`Pair`, `Edge`, `col_runs`, `level` of `line.rs`, `pub(crate)`). `rows` and `cols` one scan, x and y swapped; the cut clips the scan lines or the runs. Agreed, the author: `draw` by columns where the slab has fewer columns than rows in the frame, else by rows, one compare: a trace's segment, a column or a few wide and steep, by columns, in a strip too; a long steep slab in a strip by rows. Tested at 4 and 8 bpp, rows, columns and `draw`, against `direct` pixel by pixel, 3,025 slabs, both cuts; in strips of 1, 5 and 16 rows the same bytes as the whole frame; slabs over each other by the rule of the inks; a trace's segments tiling; `Slab::line` the same as `Line` more than the width plus 2 pixels from the ends; the levels against the exact area, 16 × 16 samples a pixel, the worst 0.71 of a level, the mean 0.059.

The bench: the cases of step 2 as slabs (`Slab::line`, by `draw`); the line at 70°, width 8, in strips of 16 rows; the fan of 24; the four traces of "The trace, measured", 240 samples, width 2: a slab a segment cut at the samples' columns by `draw` and by `rows`, a thick line a segment by `Line::draw`, whole and in strips of 16 rows (`bench/slab_cases.rs`, both boards; `bench/nucleo/run_slab.sh`, the Sunton's key `e`). In strips a segment made only for the strips it reaches: a slab cut at a column is a parallelogram with vertical sides `w·√(1 + m²)` long, reaching `w/2 · (1 + |rise|)` past its samples. On the boards: the traces by `draw` the same bytes as by `rows`; in strips the same bytes as whole. µs, the primitives' slab (rows only) / 8 bpp / 4 bpp:

| case | G0 `s` | G0 opt 3 | C3 `s` | C3 opt 3 |
|---|---|---|---|---|
| 0°, w 2 | 82 / 99 / 113 | 74 / 89 / 87 | 25.4 / 25.8 / 26.8 | 19.4 / 21.3 / 22.2 |
| 0°, w 16 | 201 / 214 / 253 | 170 / 191 / 203 | 51.1 / 52.2 / 59.2 | 38.3 / 39.0 / 46.4 |
| 30°, w 2 | 489 / 518 / 725 | 437 / 528 / 642 | 106.3 / 115.6 / 158.7 | 87.4 / 78.5 / 127.8 |
| 30°, w 8 | 597 / 643 / 822 | 506 / 598 / 717 | 147.1 / 156.1 / 187.5 | 121.7 / 110.8 / 154.3 |
| 45°, w 2 | 604 / 520 / 689 | 447 / 428 / 475 | 132.1 / 123.7 / 163.8 | 99.6 / 81.5 / 111.8 |
| 45°, w 16 | 900 / 841 / 1,181 | 760 / 896 / 1,063 | 197.1 / 211.1 / 318.6 | 163.5 / 175.7 / 271.8 |
| 70°, w 2 | 772 / 447 / 591 | 658 / 447 / 477 | 166.9 / 106.3 / 141.6 | 132.5 / 86.2 / 111.8 |
| 70°, w 8 | 829 / 562 / 770 | 688 / 585 / 668 | 197.2 / 138.1 / 200.6 | 159.0 / 114.2 / 165.9 |
| 70°, w 16 | 904 / 725 / 1,020 | 739 / 771 / 928 | 218.3 / 182.6 / 281.6 | 179.2 / 153.0 / 239.7 |
| 70°, w 8, strips of 16 | – / 1,001 / 1,284 | – / 912 / 1,124 | – / 232.4 / 292.1 | – / 165.7 / 236.7 |
| the fan of 24 | 13,409 / 10,609 / 14,058 | 11,305 / 10,509 / 11,961 | 2,979 / 2,430 / 3,265 | 2,388 / 1,838 / 2,609 |
| traces, slabs, `draw` | 223,231 / 46,270 / 51,245 | 156,870 / 46,177 / 48,470 | 46,926 / 8,616 / 9,981 | 35,674 / 7,837 / 8,952 |
| traces, slabs, `rows` | 223,231 / 220,142 / 264,005 | 156,870 / 144,817 / 196,399 | 46,926 / 47,048 / 58,487 | 35,669 / 30,528 / 35,809 |
| traces, lines | 108,029 / 109,328 / 118,422 | 87,049 / 91,123 / 93,533 | 22,046 / 22,831 / 24,918 | 17,591 / 18,415 / 19,866 |
| traces, slabs, `draw`, strips of 16 | – / 144,757 / 151,145 | – / 135,141 / 136,657 | – / 25,490 / 27,301 | – / 22,220 / 23,661 |
| traces, lines, strips of 16 | – / 231,773 / 260,662 | – / 206,505 / 221,934 | – / 47,473 / 55,684 | – / 37,246 / 44,759 |
| stack, bytes, the lines; the traces | 424 / 912 / 896; 2,056 / 1,232 / 1,224 | 448 / 864 / 848; 1,168 / 1,208 / 1,264 | 264 / 380–392 / 376–392; 1,496 / 536–696 / 552–696 | 248 / 500 / 532; 676 / 588–948 / 604–996 |

The traces' lines: `Line::draw` a segment, the primitives' `Line` in the primitives' column. The stacks the bench's function, more inlined than in the first run of the step. The levels of the cases 0 to 13 the same as the primitives' on both boards (a checksum). The G0's TIM2 now and then does not count through a run (every case 0 cycles, the levels right), about one run in four, the same ELF fine the next time; `run_slab.sh` runs again until it counts; the runs that counted the same within a few cycles. The cause not found.

Rows against columns, each line case by `rows` and by `cols` alone, the same bytes (`SCAN=1 run_slab.sh`, the Sunton's key `e`): the time by columns over the time by rows, widths 2, 8 and 16; `draw` takes rows at 0° and 30°, columns at 45° and 70°:

| angle | G0 `s`, 8 / 4 bpp | G0 opt 3, 8 / 4 bpp | C3 `s`, 8 / 4 bpp | C3 opt 3, 8 / 4 bpp |
|---|---|---|---|---|
| 0° | 5.1–9.3 / 6.1–10.9 | 5.9–10.4 / 6.2–11.1 | 5.3–8.7 / 6.8–11.0 | 5.2–7.5 / 7.0–10.5 |
| 30° | 1.27–1.44 / 1.36–1.37 | 1.23–1.24 / 1.10–1.23 | 1.29–1.54 / 1.48–1.53 | 1.02–1.25 / 1.34–1.37 |
| 45° | 0.81–0.89 / 0.89–0.97 | 0.87–0.95 / 0.77–0.95 | 0.83–0.98 / 0.91–1.11 | 0.70–0.90 / 0.83–1.07 |
| 70° | 0.55–0.75 / 0.53–0.85 | 0.53–0.80 / 0.48–0.80 | 0.59–0.78 / 0.57–0.99 | 0.47–0.73 / 0.56–0.92 |

20. The rule: `draw` takes the faster scan in 94 of the 96 cases. The two others: the C3 at 4 bpp, 45°, w 16: columns 1.11 times the rows at `s`, 1.07 at opt 3. The columns lose ground as the line widens, at 4 bpp the most: a half byte a pixel down a column. A rule weighted by the width would win 7 to 11 % in those two cases; the rule stays.
21. The slab by `draw` against `Line::draw` (step 2), at 8 bpp and `s`: 0.74 to 0.91 times on the G0, 0.71 to 0.90 on the C3; the fan 0.84 and 0.82.
22. Against the primitives' slab, rows only: slower at 0° and 30°, 1.05 to 1.21 times on the G0 at `s`, 1.02 to 1.09 on the C3; the same cost as the line's in step 2, point 8: the pair and the writes of an ink, not the work. Faster at 45° and 70°, 0.58 to 0.94 times, the columns; but 45°, w 16 on the C3, 1.07 times.
23. The traces: the slab by `draw` 4.8 times faster than by rows on the G0, 5.5 on the C3, every segment one column wide and by columns; 2.4 and 2.6 times faster than a thick line a segment, 46 ms against 109 on the G0, 8.6 against 23 on the C3. The slabs tile: no pixel twice, the width across the line at every slope. The columns of "The trace, measured" (12.8 ms on the G0, 2.1 on the C3) 3.6 and 4.1 times faster still, the width vertical.
24. In strips of 16 the traces cost 3.1 times the whole frame by slabs on the G0, 3.0 on the C3; 2.1 times by lines. A segment is made again in every strip it reaches, its setup again: a steep slab reaches more strips than its samples' rows. Still 1.6 and 1.9 times faster than the lines in strips. The line at 70° in strips by rows: 1.8 times the whole frame on the G0, 1.7 on the C3; 0.79 and 0.84 times `Line::draw` in strips.
25. 4 bpp against 8 bpp: 1.04 to 1.54 times at `s`, the slanted and wide ones the most, as the line; the traces by `draw` 1.11 and 1.16 times.
26. The stack: 850 to 910 bytes on the G0, 380 to 530 on the C3; the traces 1,210 to 1,260 on the G0, 540 to 1,000 on the C3; the bench's function. The RAM: `Slab` 60 bytes, the primitives' 44; `Line` 88. The flash on the G0 at `s`: `Slab::new` 686 bytes; `draw`, both scans inlined, 908 at 8 bpp and 1,434 at 4 bpp; `rows` alone 808 and 1,230, `cols` alone 888 and 1,412; the primitives' `new` and `rows` 1,578. At opt 3 `draw` 2.0 to 2.5 KB.

The comparison: LVGL's line with its ends left out, `raw_end` in the line's draw descriptor, set by an `LV_EVENT_DRAW_DSC_BEGIN` callback (`lv_line` has no style for it; `primitives/bench/lvgl/line.c`, `DEFS=-DRAW_END run.sh -Os line`; the Sunton's `sunton/` with `-DLINE -DRAW_END`); its two sides alone, cut by the line's area, the nearest LVGL has to a slab. The same render as step 2, point 12; without `RAW_END` the figures of step 2 again, to the cycle on the G0. TFT_eSPI has no slab. µs, at `s` and `-Os`:

| case | minimal-draw slab, 8 / 4 bpp | LVGL 9.6, `raw_end` | LVGL 9.6, the ends square (step 2) |
|---|---|---|---|
| G0, 0°, w 2 | 99 / 113 | 488 | 435 |
| G0, 30°, w 8 | 643 / 822 | 2,746 | 3,104 |
| G0, 45°, w 2 | 520 / 689 | 2,340 | 2,619 |
| G0, 70°, w 16 | 725 / 1,020 | 4,056 | 4,720 |
| G0, the fan of 24 | 10,609 / 14,058 | 153,286 | 150,068 |
| C3, 0°, w 2 | 25.8 / 26.8 | 400.6 | 315.6 |
| C3, 30°, w 8 | 156.1 / 187.5 | 1,489.3 | 1,569.5 |
| C3, 45°, w 2 | 123.7 / 163.8 | 983.3 | 1,026.6 |
| C3, 70°, w 16 | 182.6 / 281.6 | 1,775.1 | 1,962.5 |
| C3, the fan of 24 | 2,430 / 3,265 | 75,975 | 81,332 |
| stack | 0.4–0.9 KB | about 2.9 KB | about 2.9 KB |

27. LVGL's `raw_end` 10 to 16 % faster than its square ends on the G0 for the slanted lines, 3 to 10 % on the C3: two masks a row fewer. The horizontal line 12 % slower on the G0, 20 to 27 % on the C3: no end masks to leave out, the event's cost. The fan on the G0 2 % slower, on the C3 7 % faster.
28. The slab against LVGL's `raw_end`: 4.3 to 5.6 times faster on the G0, 8 to 16 times on the C3; the fan 14 and 31 times.

29. The show: three sine traces, a sample every 6 columns, 12°, 18° and 24° a sample, a slab a segment, widths 1, 2 and 4, in white, blue and orange over black; below, a line 10 wide at 35°, as a slab (its ends straight) beside the same by `Line` (its ends square). The Sunton (key `e`): drawn in 2.8 ms at 8 bpp, in strips of 16 rows 17.7 ms, every slab made again in every strip, the same bytes as the whole frame; sent in 24 ms. The Nucleo (`boards/stm32g0`, the feature `draw`, key `k`): drawn in 13.6 ms at 8 bpp, 14.5 ms at 4 bpp; expanded and sent in 87 ms. The author: the displays look good.

30. Optimise the slab now? No. Against the line it is 0.71 to 0.91 times; against LVGL 4 to 16 times faster; the rule right in 94 of 96 cases. The rest, measured, lies outside the slab:
    - a trace in strips: 3 times the whole frame, the setup a segment a strip; 145 ms on the G0 against an expansion and send of 87. The setup's share not yet measured. The trace's own step, later in the order, is the place: a segment's setup kept across strips, or cheaper for samples a column apart (the division by a constant).
    - the send: 87 ms on the G0 for the whole screen, against 46 ms for four traces; the drawing of a strip while DMA sends the last one not built.
    - 4 bpp: up to 1.5 times 8 bpp, in the writes of step 0, every primitive alike.
    - against the primitives' slab at 0° and 30°: 2 to 21 %, as the line's; 17 µs at most.
31. The trace dropped from minimal-draw, the author's decision: an oscilloscope app later, after minimal-draw, with a trace of its own. The trace in strips (points 23, 24 and 30) the app's.

### Step 4, the arc, measured

`minimal-draw/src/arc.rs`: the ring and the arc in one walk, on the half-pixel grid. `Arc::ring(cx2, cy2, r, w)` and `Arc::new(cx2, cy2, r, w, sx, sy, ex, ey)`: the centre doubled, the ends two directions, the arc clockwise from the start to the end. Four samples a pixel, at the centres of its quarters; a pixel's level by the count of its samples inside, 0 to 4 to the levels 0, 1, 2, 2, 3. Per sub-row the two circles walked to their last sample inside, by additions, from `e = -6q - 10`; the ends' lines stepped by additions from the centre, the rows above the centre the point mirror of the rows below. Up to 180° the samples in both half planes, beyond in either; a sample on the start's line inside, on the end's outside. The coordinates and the directions within ±1024: `i32`, no `i64`; one pair of multiplications an arc, the sign of the ends' cross product; none in the walk. Per sub-row up to 4 pieces, the ring's halves each cut; one function a pixel row, `draw_row`, walks both sub-rows' pieces: a pixel at a piece's end by the count of its samples, the pixels between of one count in one write. The ring the arc without a cut.

Tested at 4 and 8 bpp against `direct`, each pixel's four samples counted exactly: rings, r 1 to 40, w 1 to 9, both parities of the centre, clipped at the four edges; 1,500 random arcs, centres off the frame too, and fixed directions; strips of 1, 5 and 16 rows the same bytes as the whole frame. The Wu version before it, the levels by `F / 4M`, the cut by the ends' half planes in the rows the lines cross, kept in `minimal-draw/proto/`.

The bench: the cases of `bench/arc_cases.rs`, a frame of 240 × 240: rings r 10 w 2, r 40 w 5, r 100 w 12, a disc of radius 60; the arc of 270° from 135°, the dial's (`bench/nucleo/run_arc.sh`). The primitives' column: `WuRing` for the rings, the dial for the arcs, its ring drawn and its whole arc painted. µs, the primitives' / 8 bpp / 4 bpp:

| case | G0 `s` | G0 opt 3 |
|---|---|---|
| ring r 10, w 2 | 189 / 772 / 817 | 189 / 690 / 705 |
| ring r 40, w 5 | 721 / 2,992 / 3,163 | 700 / 2,669 / 2,760 |
| ring r 100, w 12 | 2,141 / 7,839 / 8,155 | 2,004 / 6,920 / 7,055 |
| disc, radius 60 | 1,127 / 3,434 / 3,517 | 1,087 / 2,987 / 2,976 |
| arc 270°, r 10, w 2 | 2,221 / 875 / 919 | 2,258 / 691 / 701 |
| arc 270°, r 40, w 5 | 5,289 / 3,325 / 3,491 | 5,544 / 2,635 / 2,713 |
| arc 270°, r 100, w 12 | 17,399 / 8,614 / 8,917 | 18,541 / 6,782 / 6,912 |
| arc 270°, disc, radius 60 | 48,130 / 4,437 / 4,595 | 51,938 / 3,439 / 3,447 |
| stack, bytes | 444 / 468 / 468 | 424 / 404 / 412 |

Flash on the G0 at `s`, the ring and the arc together: 1.81 KB at 8 bpp, 2.13 KB at 4 bpp (`draw` 1,250 bytes, `draw_row` 560 and 876); at opt 3 2.7 and 3.1 KB. The levels of the rings on the board the same as on the PC (a checksum).

32. The ring 3.7 to 4.1 times `WuRing`'s time at 8 bpp and `s`; the disc 3.0 times. The ring lost `WuRing`'s mirrored half rows: a pixel row both sub-rows' pieces, the left and the right half walked alike.
33. The arc 0.39 to 0.63 times the dial's time, the dial's painting of its arc included; the disc 0.09.
34. Against the Wu version, at 8 bpp and `s`, r 100: the arc as fast, 8.6 against 8.9 ms; the ring 2.5 times slower, 7.8 against 3.1 ms; a third of the flash, 1.8 against 5.5 KB; half the stack, 468 against 930 bytes; exact against its reference, where the Wu version failed one arc of the 1,500, a start line crossing just outside the outer circle.
35. The quality, against the exact annulus, 16 × 16 samples a pixel, in levels of 15: the worst 5.72, the mean 1.45; the Wu version 3.22 and 1.18. Four samples give one partial level on an edge near an axis, where the Wu circle gives two; near 45° more.
36. On the way, measured, r 100, 8 bpp, `s`: each border pixel counted against all 8 pieces, 10.9 ms for the ring and the arc; against its own pair only, the ring 7.4 ms, the arc wrong beyond 180°: the pieces of the two sub-rows do not pair where the rays merge in one sub-row; the walk over both sub-rows' pieces 9.0 and 9.6 ms; the walk's per-row array, its bounds tests and the single pixels by `raise` out, 7.9 and 8.7 ms; the iterators of `draw` as index loops, 7.8 and 8.6 ms.
37. The show: the Sunton (`bench/sunton`, key `g`), the ring of the dial, r 112, w 16, the arc from 135° to the finger, the frame cleared and the arc drawn at each touch: drawn 1.77 ms at opt 3, expanded and sent 23.6 ms. The Nucleo (`boards/stm32g0`, the feature `draw`, keys `g` the rings, `a` an arc) not shown with this version: the console of the ST-Link did not pass keys.
38. Not done: the cases on the Sunton; the comparison with LVGL and TFT_eSPI.

### Step 2, text, measured

`minimal-draw/src/font.rs`: a copy of minimal-ui's reader, the format of minimal-ui-fonts; `decode` open to the crate. `minimal-draw/src/text.rs`: `glyph(f, x, y, g, ink)`, the pen at x on the baseline y, and `text(f, font, x, y, s, ink)`, UTF-8, the advance returned. A glyph's levels 1 to 3 the ink's levels: within the ink the higher level, between inks the last write; a solid ink draws levels 2 and 3, aliased text. One function a glyph, index loops and ifs; the glyph's rows and columns clipped to the frame once, one multiplication a glyph for the first pixel inside. At 4 bpp a byte read and written once for its two pixels. No kerning, no alignment, no clip box.

Tested at 4 and 8 bpp against a direct reference, each glyph's every pixel through `Ink::index`, unclipped, then cut to the frame: texts across the four edges, at the columns −30 to 3; one ink overlapping itself, two inks, a solid ink between; 1,500 random cases of 1 to 4 texts in three inks; a frame of odd width; strips of 1, 5 and 16 rows the same bytes as the whole frame.

The bench: the cases of `bench/text_cases.rs`, the 24-pixel font of the Sunton's bench, a frame of 240 × 240: one line, "The quick brown fox", 227 pixels wide; the menu, 7 rows of 32 pixels, a label and a value in two inks. The old column: minimal-ui's `Canvas` at 2 bpp, the same texts (`bench/nucleo/run_text.sh`; the Sunton `bench/sunton`, key `n`, opt 3). µs, the Canvas / 8 bpp / 4 bpp:

| case | G0 `s` | G0 opt 3 | Sunton opt 3 |
|---|---|---|---|
| one line | 2,642 / 2,219 / 2,528 | 2,547 / 1,907 / 2,502 | 451 / 425 / 528 |
| the menu | 13,281 / 11,125 / 12,664 | 12,826 / 9,568 / 12,547 | 2,259 / 2,130 / 2,649 |
| stack, bytes | 184 / 220 / 220 | 188 / 252 / 244 | 88 / 104 / 104 |

Flash on the G0 at `s`: `text` with `glyph` inlined 380 bytes at 8 bpp, 458 at 4 bpp; `Font::glyph` 244, `decode` 148; 0.77 KB at 8 bpp, 0.85 KB at 4 bpp. The Canvas's `draw_text` 608 bytes. The levels of the three the same, on both boards (a checksum).

39. Text costs about 50 cycles a pixel of the glyph's box on the G0 at `s`, 43 at opt 3; the Canvas 60. Of the pixels of these texts 51 % at level 0, 24 % at level 3; 24 % of the glyph bytes 0.
40. Against the Canvas: 8 bpp 1.2 times faster at `s`, 1.3 at opt 3; 4 bpp 1.05 at `s`, 1.0 at opt 3. On the Sunton 1.06 and 0.85.
41. Measured, not done: the loop reads a level a pixel, a load, a bounds check and a shift each; the registers spill. Faster by a glyph byte read once for four pixels, a zero byte four pixels skipped; level 3 written as the ink's `base`; the bounds checks removed, only by `unsafe`. Kept as it is, the author.
42. The show: the Sunton, key `n`: the ring, a title, a grey box with a label and a value in orange blended towards the box, a line in white across the ring; at 8 bpp, then at 4 bpp. The screen drawn 3.4 ms at 8 bpp, 3.5 ms at 4 bpp; expanded and sent 23.6 to 23.9 ms. At 4 bpp strips of 16 rows the same bytes as the whole frame. The white text over the ring blended towards the background: a dark edge on the ring, the last write winning between inks.
43. Not done: the comparison with LVGL and TFT_eSPI; the show on the Nucleo.

### Step 4, the menu, agreed

One minimal-ui for every depth, in place of a copy: the state machine, the forms, the layout and the check once; the drawing chosen by the depth at compile time.

1. `Menu<A, B, F, const BPP: u32 = 2>`: the default keeps today's applications as they are; a firmware links one depth. At sub-step 4: `W` and `H` beside `BPP`, the screen's width and the strip's height, as minimal-draw's `Frame` takes them; one generic `Menu::new()`, the callers naming the depth in the type (`Menu<'_, _, _, _, 2>`).
2. At 2 bpp, the drawing of today: the bitmap, the tile map of roles, the clut per role; clut-dma's engine 2 bpp only. 1 bpp a possibility of the same design, not a goal.
3. At 4 and 8 bpp, `minimal-draw`'s `Frame` and inks; minimal-ui depends on `minimal-draw`.
4. The display layer in a crate of its own, `minimal-display`, shared by minimal-ui at every depth: `Bus` with `start` (feature clut-dma), `SpiBus`, `Error`, `Cmd`, the start-up sequences, `Controller`, `Orientation`, `Panel`, `Display`, the pixel formats `Rgb444` and `Rgb565`, and clut_dma's register model: `Request`, `expand()`, `Clut`, the expansions. `PixelFormat` split: COLMOD, PAIR_BYTES, MAXVAL, `rgb` and `expand_row` stay `PixelFormat`, in minimal-display; the themes' cluts, LIGHT and DARK, in minimal-ui's `Theme` over it. minimal-ui re-exports the shared items in its modules, the paths kept. The PC model of the controller (`sim.rs`) stays in minimal-ui: the tests at 4 and 8 bpp need no move (sub-step 4).
5. Focus by redrawing the rows of the two items.
6. The CLUTs of 4 and 8 bpp from the 2 bpp cluts the theme tool makes, by a `const fn` in minimal-ui: the tool and the theme files unchanged. Without a tile map the index alone picks the colour; each row reversed, as an ink runs full, 2/3, 1/3 upwards. At 8 bpp the whole clut, 64 entries: role r, code c at index 4r + 3 - c; the text of role r the ink `Ink::aa(4r)`, its background 4r + 3; a bar's edge the ink of its corner role. At 4 bpp four rows, 16 entries: content (the zones' background and text, the button frame, the slider: the track the text ink's 1/3, the marker its full), focus (the bar and its text), focus corner (the focus bar's edge), edit (the bar and its text; its edge solid, the edit corner does not fit).
6a. A button without the focus: a rounded frame of 2 pixels in the theme's text colour, the content's ink, as LVGL's outline and Material's outlined button; with the focus, filled with the focus colour, no frame.
6b. A graph at 2 bpp is possible too: a role of its own, three colours and the background a tile, aliased. 4 and 8 bpp bring anti-aliased traces, more colours where lines meet, the colour placed by the pixel, not by the tile.
7. The strip height: the application's choice, a constant at compile time.
8. `Item::Picture`: the step after the menu; there too the colours of a graph at 4 bpp, where the menu leaves none.
8a. The colours of a graph at 2 bpp (point 6b): replaced by the rule of step 5, a picture at 2 bpp in the text colour. The design that was agreed, kept for the record: one role `graph`, clut row 11, four colours set one by one in the theme file, `graph = ["#BG", "#C1", "#C2", "#C3"]` by code, no blends, as the slider's row; the theme tool warns when any of the three colours is below APCA Lc 30 against the background; the role optional in a theme; mui_2bpp's theme without it, its row 11 zero; 2 bpp only.

The sub-steps, each shown and asked:

1. `minimal-display`: minimal-ui and its boards on it; the same frames, with and without clut-dma, and in `tests/mui_2bpp`; the boards built; the demo's flash before and after.
2. The state machine apart from the drawing inside minimal-ui, no new depth: the same frames; the same flash, RAM and stack of the demo on the Nucleo.
3. The CLUTs of 4 and 8 bpp from the theme's cluts (point 6).
4. The drawing of 4 and 8 bpp: the demo menu on the PC, the strips the same bytes as the whole frame.
5. On the Sunton; measured and compared; the figures in this plan.

Sub-step 1, done: `minimal-display`, minimal-ui on it, the paths kept by re-exports; three files of minimal-ui-demo changed (`PixelFormat` to `Theme` where a `Menu` is built), no board. The gate: the workspace's tests with and without clut-dma, `tests/mui_2bpp` with and without, every crate depending on minimal-ui built (the seven boards and their variants, the template, the two GIF tools, the primitives and the Sunton bench). Flash of the default builds, text in bytes, before and after: Nucleo 36400 to 36368, AT32F405 36000 to 35984, PY32F030 36424 to 36400, arm-can-tool 54452 to 54428, Tang Nano Cortex-M1 26558 and GoRV32 29080 the same, Sunton 480178 to 480156, ESP32 86702 to 86818; data and bss the same. Each firmware links only its format and its controller: the two RGB444 cluts, no RGB565 code or clut, no other controller's sequence (`nm`, before and after).

Sub-step 2, done: the state machine in `menu.rs`; the items in `menu/items.rs`, the same at every depth, drawn through a painter, the trait `Paint` (width, glyph, text, control, bar, slider); the 2 bpp drawing in `menu/tiles.rs`: the passes, the requests, the print, and `Tiles`, the painter of the canvas and the tile map. menu.rs from 1689 to 1246 lines, items.rs 324, tiles.rs 209. The frames the same: the gate of sub-step 1, all passed. Flash of the default builds, text in bytes: Nucleo 36368 to 36184, AT32F405 35984 to 35820, PY32F030 36400 to 36208, arm-can-tool 54428 to 54320, Tang Nano Cortex-M1 26558 to 26382, GoRV32 29080 to 28888, Sunton 480156 to 480104, ESP32 86818 to 86710; RAM the same (the GoRV32's stack room 256 bytes larger, the space the code left). The demo (`nnpph1snh`, on the Sunton also `tt`), `bench` on the Nucleo, `stack` on the Sunton, before and after:

| | Nucleo z | Nucleo 3 | Sunton z | Sunton 3 |
|---|---|---|---|---|
| flash, text | 38204 to 38004 | 50784 to 50732 | 480734 to 480686 | 505756 to 505680 |
| firmware's stack | 2716 to 2692 | 2556 to 2532 | 2552 to 2552 | 2444 to 2392 |
| menu's stack | 932 to 908 | 852 to 828 | 712 to 712 | 604 to 552 |
| focus move (n, p) | −0.3 to 0 % | 0 % | +0.3 to +2.8 % | −3.0 to −4.9 % |
| whole screen (h, start) | −0.2 % | −0.1 % | +0.4 to +0.7 % | −0.8 to −1.5 % |

The times the same to the microsecond over runs: on the Sunton at z the focus moves 210 to 270 µs slower, at 3 faster. The drawing's hot code the same (`draw_glyph` the same 292 bytes, the expansion untouched); the compiler inlines `bar` no more into `draw_item`; the difference probably the place of the code in the C3's flash cache, not shown.

Sub-step 4, done: the demo menu at 8 and 4 bpp on the PC. One `Font` type, minimal-draw's, re-exported by minimal-ui. In minimal-display: `IndexRequest<BPP>` (the strip's rows, its stride, the width, the height, the CLUT), `expand_index()` the software engine, `Bus::start_index()` with the feature clut-dma, `Display::send_strip()`. `Theme` gains `LIGHT_4BPP`, `DARK_4BPP`, `LIGHT_8BPP`, `DARK_8BPP`; the menu keeps a flag, dark or light, in place of a clut pointer. `Menu<A, B, F, BPP, W, H>`, one generic `Menu::new()`, the callers naming the depth (`Menu<'_, _, _, _, 2>`). A field: its text measured, its bar, then its text; `glyph`, `text`, `control`, `slider` told the bar beneath (`bar: Option<u8>`). `menu/strips.rs`: the strips of H pixel rows, the zones' backgrounds as fills, the bars as rounded boxes of radius 8, a button without the focus a frame of 2 pixels, the send, the print (braille: a dot for 2/3 and full, one rule everywhere; PNM from the CLUT). A bar under 2 tile rows, of a font too small for the menu: not drawn. The tests: the demo's keys and the dark theme, 34 frames at 8 and at 4 bpp, blessed after looking (`demo8.txt`, `demo4.txt`); strips of 1, 5 and 16 pixel rows the same screens, braille and PNM as one strip of the screen; the tile rows sent those of 2 bpp; every 2 bpp frame the same, with and without clut-dma, and in `tests/mui_2bpp`. The gate: 23 of 23. Flash of the default builds, all 2 bpp, text in bytes: Nucleo 36184 to 36352, AT32F405 35820 to 35968, PY32F030 36208 to 36360, arm-can-tool 54320 to 54484, Tang Nano Cortex-M1 26382 to 26390, GoRV32 28888 to 29112, Sunton 480104 to 480254, ESP32 86710 to 86934. On the Nucleo the 168 bytes are the text measured before the bar (`measured`, `control`, `field`, `draw_item`); the font's move and the 4 and 8 bpp code, unused at 2 bpp, nothing.

Sub-step 5, the boards: the Nucleo and the Sunton take `--features bpp8` or `bpp4`, the strip `STRIP` pixel rows at build time, 8 by default; `tools/board_check.py` with `BOARD_DEPTH=8` or `4` against `demo8.txt` or `demo4.txt`, the dark theme last. The board check passed on both boards at 8 and at 4 bpp, 34 frames, and the PNM of the key `i` the last frame; the Sunton at 2 bpp too, 33 frames. The round demo (`round`) shown at 8 bpp on the Sunton.

The demo's keys (`nnpph1snh`, on the Sunton also `tt`), `bench` on the Nucleo, `stack` on the Sunton, RGB444, the DMA bus; flash the text in bytes; the bitmap at 2 bpp one tile row and its map; the focus move the mean of `nnpp`, the whole screen of `h`:

| Sunton | flash | bitmap | menu's stack | focus move | whole screen |
|---|---|---|---|---|---|
| z, 2 bpp | 480852 | 495 | 712 | 9.4 ms | 28.6 ms |
| z, 8 bpp, 8 rows | 482838 | 1920 | 752 | 8.5 ms | 27.3 ms |
| z, 8 bpp, 16 rows | 482894 | 3840 | 752 | 8.2 ms | 26.1 ms |
| z, 8 bpp, 48 rows | 482922 | 11520 | 752 | 7.8 ms | 24.8 ms |
| z, 8 bpp, 240 rows | 482924 | 57600 | 752 | 7.7 ms | 24.1 ms |
| z, 4 bpp, 8 rows | 483034 | 960 | 800 | 8.7 ms | 27.7 ms |
| z, 4 bpp, 240 rows | 483620 | 28800 | 800 | 7.8 ms | 24.6 ms |
| 3, 2 bpp | 506178 | 495 | 552 | 6.7 ms | 22.2 ms |
| 3, 8 bpp, 8 rows | 507794 | 1920 | 536 | 6.7 ms | 22.4 ms |
| 3, 8 bpp, 240 rows | 507914 | 57600 | 536 | 6.3 ms | 21.2 ms |
| 3, 4 bpp, 8 rows | 506240 | 960 | 584 | 6.9 ms | 22.6 ms |

| Nucleo | flash | bitmap | menu's stack | focus move | whole screen |
|---|---|---|---|---|---|
| z, 2 bpp | 38152 | 495 | 848 | 14.1 ms | 41.8 ms |
| z, 8 bpp, 8 rows | 39268 | 1920 | 892 | 13.6 ms | 45.5 ms |
| z, 8 bpp, 16 rows | 39268 | 3840 | 892 | 12.6 ms | 43.9 ms |
| z, 8 bpp, 48 rows | 39268 | 11520 | 908 | 12.1 ms | 42.0 ms |
| z, 8 bpp, 240 rows | 39268 | 57600 | 892 | 11.9 ms | 41.2 ms |
| z, 4 bpp, 8 rows | 39928 | 960 | 956 | 12.4 ms | 40.9 ms |
| z, 4 bpp, 240 rows | 39928 | 28800 | 956 | 11.1 ms | 37.5 ms |
| 3, 2 bpp | 51660 | 495 | 828 | 9.9 ms | 32.6 ms |
| 3, 8 bpp, 8 rows | 56888 | 1920 | 820 | 13.4 ms | 46.0 ms |
| 3, 8 bpp, 240 rows | 56872 | 57600 | 820 | 12.1 ms | 42.5 ms |
| 3, 4 bpp, 8 rows | 54032 | 960 | 900 | 11.8 ms | 40.0 ms |

1. The Sunton: 4 and 8 bpp as fast as 2 bpp or faster; at 3 the three depths within 2 %, at the send's limit.
2. The Nucleo at z: the focus moves faster at 4 and 8 bpp; a whole screen 9 % slower at 8 bpp, 2 % faster at 4 bpp.
3. The Nucleo at 3: 4 and 8 bpp no faster than at z, 2 bpp 22 % faster; 8 bpp 41 % slower than 2 bpp, 5.2 KB more flash. Not looked into: size first, z the realistic build (the author).
4. The flash at z: 8 bpp 1.1 KB more than 2 bpp, 4 bpp 1.8 KB on the Nucleo; 2.0 and 2.2 KB on the Sunton.
5. The strip: from 8 rows to 240 a whole screen 9 % faster on the Nucleo, 12 % on the Sunton, at z; 16 rows a third to a half of that.
6. The firmware's stack: that of 2 bpp and the bitmap's growth, within 50 bytes (the bitmap a local of `main`); the menu's own stack 40 to 110 bytes more at z.

The comparison with LVGL: the demo's four forms in LVGL, on both boards (the author), proposed next.

### Step 5, `Item::Picture`, agreed

A graph in a form; the colours of the graph the application's. Real graphs at 8 bpp; at 2 and 4 bpp graphs too, limited to the menu's colours. In place of points 8 and 8a of step 4 where they differ; the rule of the items drawn in their order, the last write winning, kept (The order).

1. The item: `Item::Picture { x, y, w, h, id }`, the region in screen pixels, y its top (not a baseline, as the other items'). No picture in a scroll group: an error of `check()`. The id of a new associated type of `App`, `type Picture`, as `Txt` and `Level`: one line more in every application.
2. The drawing: a method of `App`, `draw<const D: u32, const W: usize, const H: usize>(&mut self, id, frame: &mut Frame<D, W, H>)`, empty by default, called for each strip that meets the region, after the items before the picture, before the items after it. minimal-draw's `Frame`, no type of minimal-ui's. Screen coordinates, no clipping to the region: a drawing outside the region is the application's to avoid.
3. The CLUT: minimal-ui owns entries 0 to 63 at 8 bpp; the application knows no index. The application's colours are inks of its custom theme (the theme file named by `MINIMAL_UI_THEME`), at compile time, in flash:
    - In the TOML, named inks, `[light.inks]` and `[dark.inks]`, `trace = "#RRGGBB"`: the same names in both, an error otherwise; numbered in the order of `[light.inks]`; at most 64.
    - The theme tool: each ink three entries, the colour full, two thirds and a third, blended over the content background in linear light as the roles' blends, in RGB444 and RGB565; a constant per name, its number (`TRACE`); a theme without inks, none.
    - minimal-ui: the inks joined after the theme's 64 entries at compile time (`clut_8_with`), the 8 bpp CLUTs slices of 64 + 3 × inks entries; the names public, `minimal_ui::inks`.
    - The ink of a picture: `minimal_ui::ink::<D>(n)`, a `const fn`, in an inline const block in `draw`, `const { ink::<D>(inks::TRACE) }`. 8 bpp: ink n `Ink::aa(64 + 3n)`. 4 bpp: n 0 the text ink, `Ink::aa(0)`; n 1 the focus ink, `Ink::aa(8)` (the focus corner row, the focus colour blended over the content background). 2 bpp: n 0 the text ink. Any other n stops the build, for the depths built only.
    - A name not in the theme: a compile error by itself; an application with inks builds with its own theme, not the default.
   At 2 bpp a picture is possible, not written: drawn in the tiles of the content role, the background and the text colour at a third, two thirds and full, an anti-aliased picture in the text colour; the text colour the rule, a role of its own replaced (step 4, point 8a). A picture in a 2 bpp menu allowed, no error: until written (sub-step 8), it draws nothing. A menu without a picture: 64 entries, as now. No CLUT in RAM.
4. A change of the picture alone: a method, `menu.picture(state, id)`, sends the strips of the region's rows again: in each, the background, every item overlapping the region, the picture, in order. Whole rows, measured first; a window of the region's columns only if too slow.
5. Not a field: no focus, no tap of its own; a tap goes to the nearest field, as everywhere. The oscilloscope app: a graph, menu fields to its right.
6. The example: a package of its own, `tests/oscilloscope`, outside the workspace, as `tests/mui_2bpp`: the theme is one for the whole build (`MINIMAL_UI_THEME`, read by minimal-ui's `build.rs`), and the workspace keeps the default theme, without inks. The package: the oscilloscope example, the test of the inks, its theme (the TOML, the `.rs` made by the tool) named in its `.cargo/config.toml`; the boards that build it (the Nucleo, the AT32F405) name the same theme in their `.cargo/config.toml` for all their builds: a Cargo feature cannot set `MINIMAL_UI_THEME`, a board's sources cannot override a theme compiled into minimal-ui; the demo the same, its roles the default's; 12 bytes more at 8 bpp, the two inks. The feature `picture` chooses the application only. Not taken: the theme as a type parameter of `Menu`, given by the application's sources; a feature of minimal-ui choosing its theme file. Deferred, after Step 5 (the author): fonts and CLUT per application, the same question; the fonts are per application already (slimmed by its `build.rs`, passed as values in `Ui`), the theme could follow them, a value of the tool's `.rs` included by the application and passed as the font is, `MINIMAL_UI_THEME` and minimal-ui's `build.rs` gone; to revisit once landed. Its own reference frames; the same example at 2, 4 and 8 bpp. One trace and nothing else, no grid: a sine and its third harmonic, y = sin(x) + ⅓ sin(3x + φ), the phase φ drifting while running, the shape going from near a square (φ = 0) to near a triangle (φ = π). Drawn by minimal-draw's line: anti-aliased when stopped; while running dots or aliased lines (a solid ink), both tested, the choice after: solid segments (the author), the dots removed. The fields to the right, the minimum of an oscilloscope: the time base (an option line), the horizontal position (a bar), Run/Stop (a checkbox), and the frames a second as a text, updated once a second, in the rows of the graph, so each `menu.picture()` sends it again, with no mechanism of its own; short labels, as "T/div", "Pos", "Run", the column narrow. The example is the oscilloscope app deferred with the trace (step 3, the slab, point 31): it replaces it. The feature `picture` on the Nucleo: shown and measured. The Sunton left out (the author). A second board, the AT32F405 (`boards/at32f405`), with its touch screen: the taps tested there, as the demo's (the author: not to the nearest field): a tap selects the field with the focus, a drag moves the focus or steps the value, the swipe from the left edge back; the board gains 4 and 8 bpp first, `bpp4`, `bpp8` and `STRIP` as the Nucleo's, its pins and clocks as they are; RGB444, as now.
7. Dropped on the way: the contrast checks of a graph, a CLUT in RAM, the colours and the blends written by the application in its code, a method of the menu for the application's CLUTs.

The sub-steps, each shown and asked:

1. The item and the call: `type Picture` in every application, `Item::Picture`, `App::draw` called in the order of the items; at 2 bpp the picture drawing nothing until sub-step 8. The gate: the frames the same, with and without clut-dma, and in `tests/mui_2bpp`; every board built; the demo's flash before and after, an application without a picture the same; a picture drawing a rectangle in the menu's indices against frames of its own at 4 and 8 bpp.
2. The inks of the theme (point 3): the TOML's `inks`, the tool (the blends, the names, the same names in light and dark, the order kept: `toml`'s `preserve_order`), the theme files anew (`default.rs`, `mui_2bpp.rs`: no inks, the same cluts), `clut_8_with`, `minimal_ui::inks`, `minimal_ui::ink::<D>()`; the software expansion and `IndexRequest` read the longer CLUT as they are. The gate: the frames of sub-step 1 the same; the tool's tests; in the package of the inks (point 6), its theme with two inks, the rectangle drawn with them at 8 bpp (the application's colours) and 4 bpp (the text and the focus ink), against frames of their own; with clut-dma the same frames.
3. The change of a picture alone, `menu.picture(state, id)`, whole rows: the tile rows of the pictures of that id on the form shown marked (`item_tile_rows`), then drawn as an update's; the menu's state untouched, no `enter_pending`. A picture not on the form shown, or no form shown (after an exit): nothing sent, `Ok(())`. At 2 bpp the same code, the rows sent again unchanged until sub-step 8. `type Picture: Copy + PartialEq + 'static`: the ids compared; the bound no cost, the comparison in `picture()` only. The gate: the bytes sent the same as a whole redraw's for those rows; no row outside the region sent.
4. The example on the PC, in the package of the inks: the graph left, fields right; its frames at 4 and 8 bpp, stopped and running, the PNM shown. The application in one file, `tests/oscilloscope/scope.rs` (its state, forms, `draw`), included as the demo's `forms.rs`: by the example `examples/oscilloscope.rs` (keys in, braille or PNM out, as `preview`), by the test `tests/scope.rs`, later by the boards. The screen 240 × 240, no status row: the graph 160 × 240 left; the fields in a column of 80 pixels right, each under its short label, the fps text at its bottom (in the graph's rows). The waveform in integers: a sine table in the example, a quarter wave of 64 entries; a sample a column, φ a table index advanced a frame while running, T/div the step of x a column, Pos its offset. Stopped: 159 anti-aliased segments (`Line`) in the ink `trace`; running: dots or solid segments, a constant of the example choosing, frames of both; chosen: solid segments, the dots removed. On the PC no clock: frames simulated, φ stepped, `menu.picture()` a frame; the fps a fixed text. The frames: stopped, running at a few phases, stopped again, light and dark, at 4 and 8 bpp; strips of 1, 5 and 16 rows the same as one strip of the screen.
5. The Nucleo, the feature `picture`: shown and measured, a whole screen, a change of the picture alone, the frames a second while running (solid segments), a focus move beside the graph, the flash and the RAM with and without a picture; the figures in this plan. The theme by `.cargo/config.toml` (point 6); `picture = ["dep:minimal-draw"]`; `#[cfg(feature = "picture")]` in `main.rs`, not a second binary: `scope.rs` included in place of `forms.rs`, the keys as now, `g` the picture alone while stopped; while running the console read without waiting, a pass a frame, the frames a second counted over a second, set in `state.fps` and printed. At 8 and 4 bpp, RGB444, the SPI clock as now, strips of 8 and 16 pixel rows. No new pins, clocks or wiring.
6. The AT32F405 at 4 and 8 bpp, without a picture: `bpp4`, `bpp8`, `STRIP`, RGB444; the demo against `demo4.txt` and `demo8.txt` (`tools/board_check.py`), measured. Independent of the others; in its place, after the Nucleo.
7. The AT32F405 with the example, the feature `picture`: the taps on the touch screen, shown and measured, the frames a second while running.
8. The picture at 2 bpp, in the text colour. minimal-draw at 2 bpp: `get`, `put`, `fill`, `raise`, `vfill`, `vraise`, `row_bytes`, `width` (`ink.rs`) and `text.rs`; the code stored `!index & 3`, the two low bits of the index inverted, so the content ink `Ink::aa(0)` the text colour at its three levels and the background code 0, every other ink folded onto the text colour: the same `draw` at every depth. The primitives through these writes alone (to be verified). minimal-ui: in the pass (`tiles.rs`), a `Frame<2, W, 8>` per tile row meeting the picture, `draw` called in the order of the items; the picture's tiles in the content role, one `mark_tiles` call a pass, as a field's bar (the tile map is written anew each pass); a 2 bpp menu with a picture naming its width, `Menu<'_, _, _, _, 2, 240>`. The gate: the frames the same at 2, 4 and 8 bpp; the flash and the times of the 4 and 8 bpp builds before and after; the example's frames at 2 bpp; minimal-draw at 2 bpp measured on hardware. The canvas of the menu's items and the frame of the picture two writers of the 2 bpp bitmap, left so for now.

Then the documents: DESIGN.md, OVERVIEW.md, SKILL.md, AGENTS.md; what README.md has outdated, said. SKILL.md, for a user interface with a picture: `Item::Picture` and its region, `type Picture` in `App`; `draw` in screen coordinates, inside its region; the inks named in the application's theme (`[light.inks]`, `[dark.inks]`), drawn with `ink::<D>(inks::NAME)`: at 8 bpp all the theme's, at 4 bpp the first two (the text and the focus ink), at 2 bpp the first (the text ink), more a compile error; `menu.picture(state, id)` sending the region's rows again, a text in those rows with them; taps as the demo's, not to the nearest field (the author); short labels in a narrow column; "A text over a picture shows its anti-aliased edge in the content background: where a text lies over a picture, draw the picture there in the text's background colour."

Sub-step 1, done: `type Picture` and `App::draw()`, `Item::Picture`, drawn in the strip in the order of the items (`Strip::item`); at 2 bpp nothing drawn; the checks: the region on the screen and below the status row, a picture in a scroll group an error, the tiles a field colours kept; minimal-draw's `Frame` and `Ink` re-exported by minimal-ui, as `Font`; `type Picture = ();` in every application. The gate: the frames the same (the workspace, with and without clut-dma, `tests/mui_2bpp` with and without); every board and variant built; `tests/picture.rs`, a rectangle in the colour of the focus bar between two labels, beside two buttons, its frames at 8 and 4 bpp (`picture8.txt`, `picture4.txt`, the same screens), strips of 1, 5 and 16 rows the same, at 2 bpp the screens of the form without the picture. The anti-aliased edge of a label over the rectangle in the content background: the rule for SKILL.md above. Flash of the default builds, text in bytes, an application without a picture, before and after (accepted, the author): Nucleo 36372 to 36544, at 8 bpp 37240 to 37356, at 4 bpp 37892 to 38024; AT32F405 35968 to 36112; PY32F030 36360 to 36476; arm-can-tool 54484 to 54652; Tang Nano Cortex-M1 26390 to 26506 (clut-dma), 26510 to 26646; GoRV32 29112 to 29368, 29176 to 29400; Sunton 134560 to 134688; ESP32 117152 to 117248. The growth: the arms of the picture in the matches of the menu on the board (`Menu::update` and the helpers inlined, `in_pass`, `draw_item`); `layout()` without an arm of its own, the picture with the label's, 24 bytes less.

Sub-step 2, done: the theme tool reads `[light.inks]` and `[dark.inks]`, the order kept (`preserve_order`), each ink three entries over the content background, a constant per name in the module `inks`; errors: an ink in one section only, a name not lower case, a colour, more than 64 inks; its tests 7 to 10. `default.rs` and `mui_2bpp.rs` made anew: empty inks, the cluts the same. minimal-ui: `clut_8_with`, the 8 bpp CLUTs slices; `ink::<D>()`; `minimal_ui::inks`. `tests/oscilloscope`, a package outside the workspace: its theme the default's roles and two inks, trace and marker; `tests/inks.rs`, six bands, each ink full, 2/3 and 1/3, light and dark, at 8 and 4 bpp, against `ref/inks8.txt` and `ref/inks4.txt`. A section with inks gives every role, as any section: left as it is (the author). The gate: the workspace 242 passed, with clut-dma 112, `tests/mui_2bpp` 8 with and without, `tests/oscilloscope` 2 with and without, the picture frames of sub-step 1 the same. Flash of the Nucleo, text in bytes, the same as after sub-step 1: 36544, bpp8 37356, bpp4 38024.

Sub-step 3, done: `Menu::picture()`, the tile rows of the pictures of that id on the form shown marked, then `draw`, as an update; `type Picture: Copy + PartialEq + 'static`. `tests/picture.rs`: the picture shaded by the state, sent by `picture()` and by a whole redraw; the rows sent the region's alone, pixel rows 64 to 159, the screen the same as the whole redraw's, at 8 bpp in strips of 240, 16, 5 and 1 rows, at 4 bpp of 240 and 5, at 2 bpp (the screen unchanged); a form without the picture, nothing sent. The gate: the workspace 244 passed, with clut-dma 114, `tests/mui_2bpp` 8 with and without, `tests/oscilloscope` 2 with and without; every board built; flash of the default builds the same as after sub-step 1 (no application calls `picture()`).

Sub-step 4, done: `tests/oscilloscope/scope.rs`, the application: the state, a quarter-wave sine table of 65 entries (the peak included), the 160 samples kept in the state (320 bytes), computed again after a change or a frame; `draw` builds the segments that meet the strip alone, `Line` 2 pixels wide, anti-aliased stopped, solid running; `changed()` sets `stale`, the main loop calls `menu.picture()`. The layout by `check()`: the column's items at x 168 (a field's bar a tile at each side, at 160 in the graph's tiles), each field under its label, "Run" on a line of its own (beside the checkbox it meets the corner tile), the bar and the option line 56 pixels wide (64 past the right edge). `examples/oscilloscope.rs`: the keys as `preview`'s, `f` a frame, `--4bpp`, braille or PNM. `tests/scope.rs`: a session of 9 steps (Pos, Run, three frames, stop, dark) at 8 and 4 bpp against `ref/scope8.txt` and `ref/scope4.txt`; strips of 1, 5 and 16 rows the same, with and without clut-dma. minimal-draw a dependency of the package, for `Line`. The graph the whole height: a frame sends all 240 rows, as a whole redraw.

Sub-step 5, the layout changed (the author): the oscilloscope in landscape on the 240 × 280 panel, 280 × 240: the graph 200 × 240 left, the column of 80 pixels right, its items at x 208 (a field's corner tile at 200, outside the graph); 200 samples (400 bytes). The same on the Nucleo and the AT32F405. The PC test and example on a 280 × 240 panel turned by MV (`Orientation::Rot90`), the model's screen read back transposed; the references made again. The board: the panel in landscape with `picture`, the width 280 (`Menu`, the strip, the DMA buffers); the demo 240 × 240 portrait as before. Measured again in landscape; the portrait figures below kept as measured, for that layout. The panel `Panel::new(&ST7789, 240, 280, 0, 20, Rot90)`; `WIDTH` 280 in `main.rs` and `dma_bus.rs` (the Embassy binary 240). The times, ms, as in portrait:

| | whole | picture | n | n | Run | fps |
|---|---|---|---|---|---|---|
| 8 bpp, strips of 8 | 94.4 | 94.4 | 48.2 | 36.9 | 109.1 | 10-11 |
| 8 bpp, strips of 16 | 86.9 | 86.9 | 44.3 | 33.8 | 100.3 | 11 |
| 4 bpp, strips of 8 | 81.0 | 81.0 | 42.7 | 31.4 | 93.9 | 12 |
| 4 bpp, strips of 16 | 73.3 | 73.3 | 38.7 | 28.2 | 84.8 | 13-14 |

The SPI alone, a whole screen of 280 × 240, 25.35 ms (`bench`). The buffers: at 8 bpp a strip of 8 rows 2240 bytes, of 16 rows 4480; at 4 bpp 1120 and 2240; the DMA buffers 840. Flash, text: 40416 at 8 bpp, 41116 at 4 bpp. The stack, the most used (`bench`): at 8 bpp 5876 bytes, the menu's 1612; at 4 bpp 4796 and 1652.

Where the time goes, at 8 bpp, strips of 8, a whole screen of 94.4 ms: the trace 42.8 (45 %), the expansion of the indices through the CLUT 40.7 (43 %), the wait for the SPI 5.5, the menu 5.4; at 4 bpp the trace 42.6, the expansion 32.3. The SPI's 25.35 ms is almost all hidden by the DMA: the CPU is the limit. A full frame buffer (`STRIP=240`, 67200 bytes at 8 bpp): 73.8 ms, 13 fps; at 4 bpp 61.7 ms, 16 fps.

The expansion's row and output cut to their lengths once before the loop (`expand_index_row`, RGB444 and RGB565): the checks of the row's indices gone, those of the CLUT and the output kept. The expansion alone, a whole screen of 280 × 240, from 40.7 to 30.9 ms at 8 bpp, from 32.3 to 28.8 at 4 bpp; the oscilloscope's whole screen from 94.4 to 84.8 ms at 8 bpp, from 81.0 to 79.8 at 4 bpp. The demo in RGB565, a whole screen: from 51.5 to 41.4 ms at 8 bpp, from 58.1 to 50.0 at 4 bpp.

Sub-step 5, done (portrait, 240 × 240): the Nucleo, the feature `picture` (`#[cfg]` in `main.rs`, `scope.rs` in place of `forms.rs`), `embedded-hal-nb` for the console read without waiting (in the lock already, by embassy-stm32); `scope.rs` in the font list of `build.rs` for every build; the oscilloscope's theme in `.cargo/config.toml`. ST7789, RGB444, SPI1 32 MHz, DMA, a pixel row a transfer. The times, ms: a whole screen (`r`), the picture alone (`g`), the focus T/div to Pos and Pos to Run (`n`), Run (`s`); the frames a second while running, solid segments:

| | whole | picture | n | n | Run | fps |
|---|---|---|---|---|---|---|
| 8 bpp, strips of 8 | 77.5 | 77.5 | 38.2 | 30.5 | 90.5 | 13 |
| 8 bpp, strips of 16 | 70.7 | 70.7 | 34.8 | 27.8 | 82.5 | 14 |
| 4 bpp, strips of 8 | 68.4 | 68.4 | 34.5 | 26.7 | 80.1 | 14 |
| 4 bpp, strips of 16 | 61.7 | 61.7 | 31.0 | 24.0 | 72.2 | 16 |

The graph the whole height: the picture alone the time of a whole screen. The SPI alone, a whole screen, 21.75 ms (`bench`). The demo at 8 bpp, strips of 8 (`bench`): a whole screen 46.5 ms, the oscilloscope 72.5 (`bench` builds a little faster than the others). Flash, text in bytes: the demo 36544 at 2 bpp, the same as before; 37380 at 8 bpp (24 more, the two inks in the light and the dark CLUT; the four glyphs of `scope.rs`, `/ P m v`, nothing); the oscilloscope 40304 at 8 bpp, 41108 at 4 bpp (2924 and 3084 more than the demo at the same depth). The stack, the most used (`bench`): the oscilloscope at 8 bpp 5252 bytes, the menu's 1596; the demo 4124 and 916; at 4 bpp 4364 and 1660 against 3244 and 980. `tools/board_check.py` under the oscilloscope's theme: the demo at 2 bpp 33 frames, at 8 bpp 34, none different.

Sub-step 6, the design: the AT32F405 takes `--features bpp8` or `bpp4`, the strip `STRIP` pixel rows at build time, 8 by default, parsed as on the Nucleo; at 4 and 8 bpp the bitmap one strip, 240 × BPP / 8 × STRIP bytes, no tile map; `Menu<'_, _, _, _, BPP, 240, STRIP>`, the helpers naming `Menu` generic over the depth. The width 240, portrait: the width and the landscape panel come with the oscilloscope (sub-step 7). The pins, the clocks, SPI3 at 27 MHz, the DMA bus, RGB444 and the touch unchanged. The theme the default; the oscilloscope's in the board's `.cargo/config.toml` with the example (sub-step 7). The feature `template` stays 2 bpp (the author): the plan names the demo, and the template has no reference frames at 4 and 8 bpp. Measured: `tools/board_check.py` at 8 and 4 bpp against `demo8.txt` and `demo4.txt`; the times of the demo's keys at strips of 8 and 16, against 2 bpp; the flash, the RAM, the stack (`bench`).

Sub-step 6, done: the AT32F405 at 8 and 4 bpp, `bpp8`, `bpp4`, `STRIP`; the type `BoardMenu` for the menu at the board's depth; `template` with `bpp4` or `bpp8` a compile error. The 2 bpp build unchanged, 36112 bytes. The board check: the board shows the demo on the whole panel (`DEMO_HEIGHT` 280) and the references are 240 × 240, so the check fails at every depth, at 2 bpp too, as before this sub-step; checked with a build of 240 for the check only (the author), reverted after: at 8 and at 4 bpp 34 frames, the screens all the same, and the PNM of the key `i` the last frame; frame 0 reported for its rows, -3 to 37 against 0 to 29, the board clearing all 320 rows of the panel's memory at start-up, as at 2 bpp. Braille (`v`) and PNM (`i`) shown at 8 bpp on the panel of 240 × 280. The demo's keys (`nnpph1snh`), `bench`, RGB444, SPI3 27 MHz, the DMA bus; the screen 240 × 280; flash the text in bytes, the build without `bench`; the stack the whole and the menu's; the focus move the mean of `nnpp`, the whole screen of `h`:

| AT32F405 | flash | bitmap | stack | menu's stack | focus move | whole screen |
|---|---|---|---|---|---|---|
| 2 bpp | 36112 | 480 | 2460 | 780 | 7.96 ms | 32.76 ms |
| 8 bpp, 8 rows | 37044 | 1920 | 3888 | 784 | 7.48 ms | 32.10 ms |
| 8 bpp, 16 rows | 37108 | 3840 | 5816 | 784 | 7.42 ms | 31.64 ms |
| 4 bpp, 8 rows | 37644 | 960 | 2984 | 840 | 7.61 ms | 32.50 ms |
| 4 bpp, 16 rows | 37644 | 1920 | 3944 | 840 | 7.54 ms | 32.08 ms |

The SPI the limit at every depth: 240 × 280 in RGB444 at 27 MHz, 29.9 ms; 8 bpp no slower than 2 bpp at 216 MHz, unlike the Nucleo at 64 MHz.

Sub-step 7, the first half (the author): the oscilloscope on the AT32F405 without the taps, the Nucleo's feature `picture` carried over: `scope.rs` in place of the demo, the panel in landscape (`Panel::new(&ST7789, 240, 280, 0, 20, Rot90)`, the image upright on the glass), `WIDTH` 280 in `main.rs` and `dma_bus.rs`, the panel's memory cleared at start-up with the columns 320 and the rows 240 (MV); the oscilloscope's theme in `.cargo/config.toml` for every build; `scope.rs` in the font list of `build.rs`; while running a frame when no key came, "fps N" each second. The touch as for the demo, in the panel's portrait axes: the taps, the second half. The demo at 8 bpp 24 bytes more, 37068, the inks of the theme; at 2 bpp unchanged, 36112. The oscilloscope in landscape, 280 × 240, RGB444, SPI3 27 MHz, DMA, running; the strip in bytes, a whole screen (`r`), the frames a second:

| strip | 8 bpp | whole | fps | 4 bpp | whole | fps |
|---|---|---|---|---|---|---|
| 2 rows | 560 | 40.3 ms | 25-26 | 280 | 40.1 ms | 25-26 |
| 4 rows | 1120 | 38.1 ms | 26-27 | 560 | 38.0 ms | 26-27 |
| 8 rows | 2240 | 37.6 ms | 27 | 1120 | 37.5 ms | 27 |
| 16 rows | 4480 | 36.8 ms | 27 | 2240 | 37.1 ms | 27 |
| 32 rows | 8960 | 36.0 ms | 28 | 4480 | 36.3 ms | 27-28 |
| 60 rows | 16800 | 35.9 ms | 28 | 8400 | 36.1 ms | 28 |
| 120 rows | 33600 | 35.5 ms | 28 | 16800 | 35.8 ms | 28 |
| 240 rows, the whole frame | 67200 | 35.4 ms | 28 | 33600 | 35.6 ms | 28 |

The SPI the limit: 280 × 240 in RGB444 at 27 MHz 29.9 ms, at most about 33 fps; the depth makes no difference, the whole frame 1 fps more than strips of 8 for 30 times the RAM. The Nucleo at 8 bpp, strips of 8: 11-12 fps, the CPU the limit. At strips of 8, `bench`: the stack 5112 bytes at 8 bpp, the menu's 936; at 4 bpp 4040 and 992. Flash, text: 40672 at 8 bpp, 41392 at 4 bpp.

Sub-step 7, the second half, the design: the touch as the demo's (the author), in the landscape axes: the driver turns its samples (`cst816t::Config`: `swap_xy`, `mirror_x`, `mirror_y`, 280 × 240), the combination worked out from the MADCTL and verified by tapping the four corners of the glass, a line on the console for the check only; `touch-nav`'s panel 280 × 240, the margins swapped (6 left and right, 14 top and bottom). Not `Event::Tap`: a tap does not go to the nearest field. Measured: the time of a touch's update, stopped and running; the frames a second with a finger on the glass; the taps tried on the glass.

Sub-step 7, done: the touch in landscape, as the demo's. The driver's samples turned: `swap_xy` and `mirror_x` (x 279 less the panel's y, y the panel's x), the 180° turn of what the corner taps first suggested (`mirror_y`): with that one, dragging down moved the focus up and dragging right stepped Pos down (the author); checked again on the glass by dragging, right. A bug found on the glass (the author): a step of Pos by a touch sent only the rows of the bar, the graph in those rows new and the rest old: the stale picture was sent after a key only; now in `follow()`, after a key and after a touch; the count of frames restarted while stopped. The touch read between frames while running. The times of a touch's update, running, 8 bpp, strips of 8: a focus move (Next, Prev) 5 to 25 ms, mean 13.6; a step of Pos (Inc, Dec) with the picture sent again 41 to 46 ms, mean 42 (5.4 at an end, no change); a tap on Run (Select) 41 to 48 ms, the picture sent again; the back swipe, a whole screen, 37.7 ms. The frames a second: 27 to 28 untouched, 25 to 26 while dragging the focus, 16 to 19 while dragging Pos. Flash, text: 40680 at 8 bpp, 41388 at 4 bpp; the demo unchanged.

Sub-step 8, the design: minimal-draw's row writes and `text.rs` at 2 bpp, 4 pixels a byte, the first in the high bits, as minimal-ui's canvas; the code stored `!index & 3`. In the pass (`menu/tiles.rs`) a `Frame<2, W, 8>` over each tile row of the bitmap a picture meets, `draw` in the order of the items, the picture's tiles in the content role, one `mark_tiles` call a pass. A 2 bpp menu with a picture names its width, `Menu<'_, _, _, _, 2, 280>`; a width other than the screen's an `assert!` in the pass, a panic at the first picture drawn (the author), nothing more. The canvas and the picture's frame two writers of the bitmap, left so (the author). The oscilloscope at 2 bpp: `--2bpp` in the example, `scope2.txt` in its test, passes of one tile row and of the whole screen; on the Nucleo and the AT32F405 the feature `picture` without `bpp8` or `bpp4`, measured: the whole screen, the picture alone, the frames a second, the flash, the stack. The gate: the frames the same at 2, 4 and 8 bpp, with and without clut-dma, and `tests/mui_2bpp`; the flash of the 4 and 8 bpp builds before and after; the 2 bpp demo's flash the same; minimal-draw at 2 bpp measured on hardware.

Sub-step 8, done in part: minimal-draw at 2 bpp, its writes and its text; `tests/bpp2.rs`, every shape and the text the same indices at 2, 4 and 8 bpp, whole and in strips. The pass draws a picture into a `Frame<BPP, W, 8>` over each tile row it meets, its tiles in the content role. The menu's depth names the strips and the picture's frame, `send_strips::<BPP>`, not 4 and 8 by name: a build compiles the application's `draw` at its own depth alone, so an ink of 8 bpp only stays allowed in an 8 bpp build (the author). The picture test: the rectangle at 2 bpp index 1, `picture2.txt`; passes of 1, 3 and 7 tile rows the same as the whole screen. The oscilloscope: `--2bpp`, `scope2.txt`; the trace in the text colour, solid while running, anti-aliased when stopped. The frames: 8 and 4 bpp unchanged, with and without clut-dma.

The flash, the Nucleo and the AT32F405, before and after: the 8 and 4 bpp builds unchanged to the byte, with and without the picture; the 2 bpp oscilloscope about 4 KB more, the drawing. The 2 bpp demo, no picture, 176 bytes more on the Nucleo (36544 to 36720), 168 on the AT32F405 (36112 to 36280): `type Picture = ()` lets a picture exist, the branch of the pass kept; the width's `assert!` 32 of them. Accepted, the cost of the 2 bpp picture (the author). Measured, not taken: the demo's `type Picture` an empty enum drops every picture path, 36372 on the Nucleo.

The oscilloscope at 2 bpp on the AT32F405 (280 x 240, RGB444, a bitmap of one tile row): 22 to 23 frames a second running (25 to 28 at 8 and 4 bpp); the whole screen 44.2 ms, the picture alone (`g`, the screen's height) 44.2 ms; bitmap 560 + tile map 18 bytes; stack 3908, the menu's 1404; flash 40492 (8 bpp 40680, 4 bpp 41388).

The oscilloscope at 2 bpp on the Nucleo (280 x 240, RGB444, SPI1 32 MHz, a bitmap of one tile row): 9 frames a second running; the whole screen 113.3 ms, the picture alone (`g`) 113.2 ms; stack 4152, the menu's 1560; flash 40360 (8 bpp 40376). At 8 bpp in the same session: 12 frames a second, the whole screen 84.8 ms. The Nucleo CPU-bound, the 2 bpp screen 28.5 ms slower; the AT32F405 SPI-bound, 4 to 8 ms slower.

The documents, the preview: `sim::preview()` was at 2 bpp, no width, a panel 240 x 320 in portrait: a picture stopped it (the width's `assert!`), nor a picture in colours, nor a landscape screen. Now `preview::<A, BPP, W>()` (the author): at 2 bpp a bitmap of the whole screen, at 4 and 8 bpp strips of 8 pixel rows, as the boards'; a screen wider than 240 on the panel turned by 90 degrees. The callers `preview::<_, 2, 240>`: the template, the demo's example and `tests/demo.rs`. The oscilloscope through it at 2, 4 and 8 bpp: the PNM the same as its test's first frames; braille at every depth.

Step 5, done: `Item::Picture` in eight sub-steps, then the documents: AGENTS.md (`ea01567`), DESIGN.md (`5bbc4af`), the preview at a depth and a width (`57abeda`), SKILL.md (`70d6492`), OVERVIEW.md with the oscilloscope's GIF (`0cfce8e`). Deferred (the author): the figures of OVERVIEW.md measured on `027ed79` and before, measured again. README.md outdated, said to the author: minimal-draw at 2 bpp too (line 9), the PY32F030's flash 36360 now 36700 (lines 16 and 196), no word of 4 and 8 bpp, the picture, the oscilloscope.

### Fonts and the theme per application, agreed

The step after Step 5 (the author), deferred from sub-step 5: an application's fonts and theme its own, chosen in its sources; a board with two applications chooses both by a feature.

1. The problem: the theme compiled into minimal-ui, named by `MINIMAL_UI_THEME` in `.cargo/config.toml`, read by minimal-ui's `build.rs`: one theme a build of minimal-ui, a Cargo feature cannot choose it. The Nucleo and the AT32F405 set the oscilloscope's theme for every build, the demo's too; `tests/oscilloscope` and `tests/mui_2bpp` outside the workspace for it alone; one workspace, one theme.
2. The fonts are the application's already: its `build.rs` makes them, `Ui` passes them as values. The boards' `build.rs` lists the forms of the application built, by the feature (`CARGO_FEATURE_PICTURE`), not `scope.rs` for every build. No change in the crate.
3. The theme a type of the application, not a value: the tool's `.rs` defines a type and its colours, `pub struct Theme; impl minimal_ui::Theme for Theme { LIGHT_444, DARK_444, LIGHT_565, DARK_565, the inks }`, and `pub mod inks`; the CLUTs of 4 and 8 bpp computed at compile time from them, as now. The application includes the file in its sources. minimal-ui's default a type too, `minimal_ui::DefaultTheme`. minimal-ui's `build.rs` and `MINIMAL_UI_THEME` go, and the `[env]` of every `.cargo/config.toml`. A value would link every CLUT, two formats at three depths, about 1.2 KB of flash; a type keeps those used, no pointer, no indirection, no cost at run time. With clut-dma the cluts' alignment and the section `.clut` by a macro of minimal-ui, `minimal_ui::place!(NAME, CLUT)`, its definition chosen by minimal-ui's feature `clut-dma`, as the placement now; the tool's file calls it for its four cluts of 2 bpp (the author). Not `#[cfg_attr(feature = "clut-dma", …)]` in the tool's file: in an application without that feature Cargo warns, `unexpected cfg condition value: clut-dma` (tried in the template).
4. Named in `App`: `type Theme = minimal_ui::DefaultTheme;`, a line beside `type Picture`, in each implementation (22); not a parameter of `Menu`.
5. The names: `Theme` the colours; the pixel format `PixelFormat` alone, the parameter `F` of `Menu`. `tests/pass.rs` and `tests/rgb565.rs` change with it.
6. `ink::<D>(n)` at 8 bpp: the check of the number against the theme's inks dropped, the names coming from the theme file; a raw number past them the application's error. The checks at 2 and 4 bpp kept.
7. `tests/oscilloscope` and `tests/mui_2bpp` into the workspace.
8. The gate: the tool's new form, `default.rs`, `mui_2bpp.rs` and `oscilloscope.rs` made again; the frames the same, with and without clut-dma; every board built, its flash before and after; the Tang Nano with clut-dma, its cluts in `.clut` (the map).

Fonts and the theme per application, done: the trait `Theme` the colours, twelve cluts (2, 4 and 8 bpp, light and dark, RGB444 and RGB565), chosen by the pixel format (`F: PixelFormat`) and the depth in the menu; `type Theme` in `App`; the tool's file a module of the application, the type `Theme`, its consts, `minimal_ui::place!` for the four cluts of 2 bpp, the CLUTs of 8 bpp with the number of their entries written out; minimal-ui's own `DefaultTheme`, `themes/default.rs` included (`extern crate self as minimal_ui`); `build.rs`, `MINIMAL_UI_THEME`, the `[env]` of the boards and the tests, the template's `.cargo/config.toml`, the inks' count and its check at 8 bpp gone. `tests/mui_2bpp` and `tests/oscilloscope` in the workspace. The boards' `build.rs` lists the forms by the feature `picture`. The gate: the three theme files made again, their colours the same; the workspace 264 tests (251, mui_2bpp's 8, the oscilloscope's 5), with clut-dma the demo 115, mui_2bpp 8, the oscilloscope 5; clippy and fmt clean; the template and the ESP32 built. Flash, text in bytes, before and after: the demos the same within 24 bytes (the STM32G0 36720 and 36720, the AT32F405 36280 and 36280, the PY32F030 36700 and 36692, arm_can_tool 54844 and 54840, the Tang Nano 26694, 26810 and 29592 unchanged, the ESP32-C3 image 216 bytes less); at 8 bpp 24 bytes less (the STM32G0 37420 to 37396, the AT32F405 37068 to 37044): the demo without the oscilloscope's two inks; the oscilloscope about 5.4 KB less on both boards (the STM32G0 at 2 bpp 40360 to 34948, the AT32F405 40492 to 35088): its fonts without the demo's characters. The Tang Nano with clut-dma: the cluts in `.clut`, at 0x80000000 and 0x80000080 on the Cortex-M1 as before, at 0x40007300 on the GoRV32.

### The arc replaced, agreed

The step after the fonts and the theme (the author): minimal-draw's arc, `arc.rs`, replaced by a scanline arc after QuickDraw's `DrawArc`, if faster and smaller. The use: an arc dragged to set a value, as on a watch (Wear OS, Apple Watch).

1. The search, measured. The bench: `primitives/bench/circ_cases.rs` and `new_arc_cases.rs`; the Nucleo by `nucleo/run_circ.sh`, the results in `nucleo/results-circ.txt`; the Sunton by key `p`, the results in `sunton/results-circ.txt`. The centre on a pixel corner, the radii whole pixels; rings of outer and inner radius 11 and 9, 43 and 37, 106 and 94, a disc of radius 60, and an arc of each.
   - A row of coverage at 4 × 4 samples, 4 levels (`~/src/circ/arc.rs`, the start fixed at +X): exact; closer to the exact annulus, in levels of 15 the worst 3.44 and the mean 1.16, minimal-draw's 5.72 and 1.39. The time 1.1 to 4.4 times minimal-draw's on the G0 at `s`, 1.7 to 8.2 times on the C3 at opt 3: four sub-rows a pixel row, every pixel of the row cleared, counted, mapped and scanned.
   - `minimal-draw/src/new_arc.rs` (the author's), 2 × 2 samples as minimal-draw's: per sub-row at most two spans, the end's line stepped by a fixed step and its remainder; the frames the same bytes as minimal-draw's. The G0 at `s`: through its row of levels 0.76 to 1.73 times minimal-draw's time, its rows alone 0.54 to 0.78, its spans straight into the frame 0.61 to 0.88, merged by minimal-draw's `draw_row` for two pieces.
   - QuickDraw (the sources of 1984) and u8g2. QuickDraw's arc: an oval cut by two lines, each line active in the half it points into, the lines flipped at the middle row; at most 3 runs a row; 1 bpp. u8g2's arc: a circle one pixel wide, each pixel tested by an approximate arctan. Neither anti-aliased.
   - `new_arc.rs` with two ends as QuickDraw's: exact against a count by the angles, 32,792 cases. The frames minimal-draw's, except at exactly 180°: there minimal-draw's leaves out the samples on the start's line, against its own rule. Straight into the frame, against minimal-draw's time: the C3 at opt 3 0.90 to 0.99; the C3 at `s` the rings 1.08 to 1.12, the dial 0.92 to 0.98; the G0 at `s` the rings 1.14 to 1.16, the dial 0.97 to 1.01. The rings lose in the sub-row: the ring's spans and the cut's intervals intersected by a general loop.
2. The criteria: faster and smaller than `arc.rs` at opt-level `s`. The ESP32-C3 first, the Cortex-M0+ second: everything else the same, RISC-V decides.
3. The code: fast and simple; written straight into the frame, no row of levels.
4. The API of `arc.rs` kept: `Arc::ring(cx2, cy2, r, w)`, `Arc::new(cx2, cy2, r, w, sx, sy, ex, ey)`, `draw` into a `Frame` in an ink. The centre on a pixel centre or a corner, the width odd or even: the same samples, their grouping into pixels shifted by one. The callers and the tests unchanged.
5. The samples on the lines: the start's in, the end's out, by the angle at every sweep. minimal-draw's fault at 180° settled by the replacement.
6. Round ends: not in this step; a later step, discussed first.
7. The bench: watch-like cases at `s`, the Sunton first, then the G0. The track ring r 112 w 16 on the 240 × 240 panel; the gauge arc from 135° clockwise to the end at several angles; and the present 8 cases.
8. The gate: the tests of `arc.rs` against `direct` (rings, random arcs, clipping, strips), the case of 180° added; the boards built; the flash and the time before and after.

The arc replaced, done: `minimal-draw/src/arc.rs` a scanline arc after QuickDraw's, the API kept. Per sub-row the circles walked by additions, each end's line stepped by a fixed step and a remainder in the half it points into; the kind of each half as bits, one intersection of the lines' intervals, the union only around the half's middle; at most 3 pieces a sub-row, closed by an end marker, written straight into the frame by `draw_row`. No symmetry: the walk is 13 to 19% of the time on the C3, symmetry would save at most half of it, at the cost of code. The bytes the old arc's except at exactly 180°, where the samples on the start's line are now inside; the test `half_turns` against a count by the angles. The bench: `primitives/bench/arc_watch_cases.rs`, the old arc (`arc_old.rs`) and the new called alike, every argument through `black_box`; the results in `nucleo/results-arcw.txt` and `sunton/results-arcw.txt`. At opt-level `s`, the new arc's time over the old's, 8 bpp (4 bpp within 0.03):

| case | ESP32-C3 | G0 |
|---|---|---|
| rings r 10, 40, 100 | 0.85 to 0.88 | 0.94 to 0.96 |
| disc r 60 | 0.74 | 0.84 |
| dial, 270° from 135° | 0.67 to 0.77 | 0.75 to 0.85 |
| track r 112 w 16 | 0.88 | 0.96 |
| gauge from 135°, 45° to 270° | 0.39 to 0.77 | 0.44 to 0.85 |

The flash at 8 and 4 bpp: 5210 bytes against 5346 on the C3, 4524 against 4584 on the G0; at one depth on the C3, by what the compiler inlines, 100 bytes less to 34 more. The stack: 388 bytes against 372 on the C3, 532 against 484 on the G0. Accepted by the author, RISC-V deciding.

### No picture, an empty enum, agreed

The question (the author): a menu without pictures pays for them. Measured, the demo's text in bytes, `type Picture = ()` against an empty enum: the Nucleo 36720 against 36372 at 2 bpp, 37396 against 37232 at 8 bpp, 38040 against 37892 at 4 bpp; the AT32F405 36280 against 35968, 37044 against 36844, 37644 against 37460. `()` has a value: the picture's paths kept in the pass and the strip; an empty enum has none: the compiler drops them. Sub-step 8 measured the 2 bpp figure and did not take it; the 8 and 4 bpp cost, 148 to 200 bytes, not measured then.

1. An application without a picture: `type Picture` its empty enum, the one it has already for a kind of value its forms do not use, `#[derive(Clone, Copy, PartialEq)]`. No new type in minimal-ui.
2. One empty enum an application (the author): a name for a list alone (`NoList`) becomes `No`; the template's `None_` kept, as SKILL.md names it.
3. Changed: the demo (`forms.rs`), `arm_can_tool.rs`, the template, the Sunton's `round.rs`, `tests/mui_2bpp`, the test applications of minimal-ui-demo; DESIGN.md, SKILL.md.
4. The gate: the frames the same; every board built; the demo's flash before and after on the Nucleo and the AT32F405; OVERVIEW.md's figures after; README.md's outdated figures said to the author.

No picture, an empty enum, done (`5f2f34c`): the demo's text as measured; the PY32F030 36692 to 36352, the Tang Nano 20K 26694 to 26390 on the Cortex-M1 and 29592 to 29112 on the GoRV32, the Sunton 481168 to 480274; the template on the AT32F405 unchanged, 27348. OVERVIEW.md left: its memory table measured on older code, its re-measurement deferred; a column alone would mix two code bases.

### No exit button, an empty enum, agreed

The same for `type Exit` (the author): `()` has a value, the code of an exit button kept. Measured, the demo's text, `()` against its empty enum: the Sunton 480274 against 480128 at 2 bpp, 481284 against 481138 with `round`, 482188 against 482050 at 8 bpp; the Nucleo 36372 against 36284; the AT32F405 35968 against 35900.

1. An application without an exit button: `type Exit` its empty enum, as `type Picture`. The tests with exit buttons (`check.rs`, `exit.rs`) keep `()`.
2. Changed: the demo, `arm_can_tool.rs`, the template, `round.rs`, the oscilloscope, `tests/mui_2bpp`, the test applications without an exit; SKILL.md.
3. The gate: the frames the same; every board built; the flash before and after.

No exit button, an empty enum, done: sixteen applications, `check.rs` and `exit.rs` keeping `()`; SKILL.md's table, and its rule with the figures. The text in bytes, before and after: the Nucleo 36372 to 36284 at 2 bpp, 37232 to 37152 at 8 bpp, the oscilloscope at 8 bpp 34948 to 34892; the AT32F405 35968 to 35900, the template 27348 to 27268; the PY32F030 36352 to 36264; the Tang Nano 20K 26390 to 26290 on the Cortex-M1, 29112 to 28984 on the GoRV32; the Sunton 480274 to 480128, with `round` 481284 to 481138. A rule for an application: every kind its forms do not use, an empty enum.

### The dirty rows in pixel rows, agreed

The question (the author): an update sends one span of whole tile rows, at every depth; a picture sends its whole region (`menu.picture(state, id)`). At 4 and 8 bpp the strips are already pixel rows; a picture with a change in a few rows (a needle, a marker, a bar) has no way to say so.

1. One pair at every depth, in pixel rows: `lo_dirty_row`, `hi_dirty_row`, in place of `lo_tile_row`, `hi_tile_row`; none when lo is above hi. `Menu` the same size. Always one block: the changes of an update widen the one span.
2. One function, `dirty_rows(first, last)`, in pixel rows; the tile rows of a field converted where they arise (`dirty_field()`: `first * 8`, `last * 8 + 7`). `dirty_all()` the rows 0 to the screen's last; `clean()` none.
3. At 4 and 8 bpp the strips from `lo_dirty_row` to `hi_dirty_row`, H rows each, the last cut; the first not on a tile row; an item drawn where its rows meet the strip's. At 2 bpp the span rounded out to tile rows (`lo / 8`, `hi / 8`): the passes and the requests unchanged.
4. A picture: `menu.picture(state, id, first, last)`, pixel rows of the screen, as `App::draw` draws in screen coordinates; clipped to the region of each picture of that id on the form shown; rows outside every such region, or first above last, nothing sent. One call, no second for the whole region: the application passes its region's rows, known from its `Item::Picture`. The signature changes: the boards' oscilloscope builds and the tests follow.
5. The gate: the frames the same; a test at 8, 4 and 2 bpp, the rows sent only those asked for and the screen the same as a whole one; timed on the AT32F405 at 8 bpp, a few rows against the whole region; DESIGN.md, SKILL.md.
6. The oscilloscope (the author): its trace nearly the whole height, little gained. Pos dropped, V/div in its rows (label at 88, an `Option` at 120): 1V, 2V, 5V, a `Sel` beside T/div, 1V the default; the amplitude by a multiplier, 168, 84, 34, no division: about ±112, ±56, ±22 pixels. `type Num = No`. `samples()` keeps the trace's lowest and highest row; the scope sends the union of the rows last sent and the new, widened by the trace's width. The references blessed anew after a look; the GIF remade. Timed on the AT32F405 and the Nucleo at the three V/div.
7. The order: minimal-ui first, its frames unchanged; then the oscilloscope; then the timing.

The dirty rows in pixel rows, done (`9fa66f7`, the oscilloscope `2f5f2af`): every frame of minimal-ui the same; `tests/picture.rs` a few rows, clipped, at 2 bpp whole tile rows. The flash on the Nucleo: the demo 16 bytes more at 2 bpp, 8 at 8 bpp. The oscilloscope's trace spans 165, 87, 39 of the 240 rows at 1V, 2V, 5V; frames a second running, at 1V, 2V, 5V: the AT32F405 at 8 bpp 28-31, 51-52, 88-91 (the whole screen 25-28), at 4 bpp 28-31, 50-52, 88-90, at 2 bpp 24-27, 42-44, 73 (22-23); the Nucleo at 8 bpp 12-13, 18-19, 26-27 (12), at 4 bpp 12-14, 19-20, 27-28, at 2 bpp 9-10, 14-16, 22-24 (9). At 2 bpp no pixel rows: the colours by tiles, clut_dma's request in tile rows; at most 14 rows an update to gain, for a picture without clut-dma (the author agreed).

### The oscilloscope's fps shown, agreed

The question (the author): the fps field is empty on the boards: set each second, never sent. Sent only on a change; the rate wobbles a frame or two a second, as the rows sent follow the trace's phase: a low-pass filter (the author).

1. In `scope.rs`, shared by the boards: `Scope::measured(frames, us) -> bool`. The rate × 16 averaged, `fps16 += (rate16 - fps16) / 4`, `rate16 = frames × 16000000 / us` in `u32`; no float, no `u64`. The fps shown changed only when the average is more than 1 fps from it; true then.
2. A change (V/div, T/div, Run): the boards restart their count, as now; the average restarts too, the first second's rate taken as it is.
3. The boards: when `measured()` is true, `Event::Refresh`, the whole screen; the console prints the fps shown. `menu.text()`, the rows of a text alone, a later step if the cost matters (it needs `Txt: PartialEq`).
4. The gate: a test of `measured()`, within ±1 nothing, a step once and settled; on both boards the fps shown steady, the rates at 1V, 2V, 5V measured again.

The oscilloscope's fps shown, done (`ef68a5c`): `tests/scope.rs` `the_fps_shown`, a wobble of 88 to 91 not shown, a change at once, a drift followed and steady. The fps shown each second over 9 seconds, at 1V, 2V, 5V: the AT32F405 at 8 bpp 29; 49 then 51; 89 then 90; at 2 bpp 25; 41 then 42; 73. The Nucleo at 8 bpp 13, 19, 27; at 4 bpp 14 then 13, 20, 27; at 2 bpp 10; 16 then 15; 23. At most one change a run after the first: the Refresh's cost not seen, the rates as before the filter. `menu.text()` not needed.

### The application's changes: dirty() and send(), agreed

The question (the author): the fps field, a text from the state, is sent only by `Event::Refresh`, the whole screen; so is a value the application changes itself (a reading in a `Num`). The menu finds the fields of a variable already, by its address (`dirty_variable()`), for the keys. A text alone (`menu.text()`), a marker a kind (`dirty_text()`), a marker by the index of an item (fragile, untyped: rejected) discussed; chosen: one generic marker, the picture folded in (the author).

1. `Dirty<A>`, an enum of what the application changed: `Flag(id)`, `Num(id)`, `Sel(id)`, `List(id)`, found by the address of the variable, as a key's change (`dirty_variable()`), no new bound; `Txt(id)`, the text fields of that id, a new bound `Txt: PartialEq`; `Picture(id, first, last)`, as `picture()` now, pixel rows of the screen clipped to the region. A new enum, not `Field`: `App::changed()` would get a variant it never receives.
2. `menu.dirty(what, state)` marks the rows, on the form shown only, a scroll group's rows shown; nothing sent. `menu.send(state)` draws and sends the marked rows, one block; nothing marked or no form shown, nothing. The next `update()` sends them too. An event (keys, touch) needs neither: `update()` marks and sends its own rows; `dirty()` is for what the application changed outside the menu, in `App::changed()` too (no handle on the menu there: marked after `update()` returns).
3. `picture()` folded in: `dirty(Dirty::Picture(id, first, last), state)` and `send(state)`. The boards, the example, the tests follow.
4. `Txt: PartialEq`: every application's `Txt` derives `PartialEq`: the demo, arm_can_tool, the template, `round.rs`, the oscilloscope, `tests/mui_2bpp`, the tests. SKILL.md: a kind's enum derives `Clone, Copy, PartialEq`.
5. The oscilloscope: the fps by `dirty(Dirty::Txt(Fps))` and `send()`, its own block, in place of `Event::Refresh`.
6. Not used, no cost: compiled only where called. The gate: the frames the same; a test of each kind, the rows sent those of its fields and the screen that of a whole redraw; the demo's flash before and after the same; every board built; the oscilloscope's fps on a board; DESIGN.md (a value or text changed by the application: `dirty()`, not `Event::Refresh`), SKILL.md.

The application's changes, done (`0a3adc7`, the oscilloscope's fps `2fa6e85`): the private `send()`, a message to a field, renamed `message()`. Every frame the same; `tests/variable.rs` a choice, a number, a flag in a scroll group, texts of one id and in a scroll group, the marks with the next `update()`; `tests/lists.rs` a list selection. The text, unused, before and after: the demo the same on the AT32F405, the template, the PY32F030, the Tang Nano, the Sunton; 8 bytes less on the Nucleo. Used: the oscilloscope 376 bytes more on the Nucleo, 380 on the AT32F405, `dirty()`'s match with the arms of the kinds used and the texts' marking. The Nucleo's fps shown as before, 13 and 27 at 1V and 5V at 8 bpp, 10 and 23 at 2 bpp. Not measured: `dirty()` inlined, an arm a call.

### The software expansion measured

The question (the author): what the software expansion costs on the STM32G0, before a 4 and 8 bpp mode in clut-dma ("To check", point 4). The Nucleo-G0B1RE at 64 MHz, the oscilloscope at 280 × 240, RGB444, SPI 32 MHz by DMA, the wire 25.2 ms a screen; release builds at "z" unless named; a whole picture (the key `g`); frames a second at 1V and 5V. The changes for the measurement temporary, reverted.

1. The expansion alone, a screen of 280 × 240, nothing sent: at 8 bpp 29.4 ms, 28 cycles a pixel; at 4 bpp 25.6 ms, 24 cycles. At opt-level 3: 13.6 ms, 13 cycles; 15.7 ms, 15 cycles. The estimate of 5 to 8 cycles ("clut-dma", point 8) 2 to 4 times low.
2. Strips of 8 rows, a whole picture: at 8 bpp 83.3 ms, 13 and 27 fps; the expansion replaced by a fill of the same bytes 73.4 ms, 15 and 28; nothing sent, the drawing alone, 50.1 ms, 20-21 and 33. At 4 bpp 82.3 ms, 13 and 27; without the expansion 74.5 ms, 15 and 28. At opt-level 3, 8 bpp: 63.0 ms, 17 and 37; 60.5 ms, 18 and 38; 37.2 ms, 27-28 and 46.
3. A strip of the whole screen (`STRIP=240`), the software engine: at 8 bpp 65.4 ms, 17 and 30 fps; at 4 bpp 61.4 ms, 17-18 and 31. At 8 bpp without the expansion 56.6 ms, 19 and 32; nothing sent 31.2 ms, 31 and 38. The menu runs with it unchanged, the panel not looked at. The strip on the stack: 67,200 bytes at 8 bpp, 33,600 at 4 bpp.
4. One strip draws in 31.2 ms, 30 strips in 50.1: each strip walks the items and the trace again, 19 ms. The send of a whole screen in software 34.2 ms against the wire's 25.2; of the expansion's 29.4 ms, 8.8 seen, the rest behind the DMA.
5. The frame rate alone makes the expansion look cheap: 4 to 12 % of an update. The criterion (the author): the CPU and the RAM the display leaves to the application, even at an acceptable frame rate. In software the CPU belongs to the display for the whole update, 83.3 ms in strips, 65.4 in one strip of the screen: a row expanded and its DMA started, 240 times a screen.
5a. A pixel row of 280 in RGB444 is 105 µs on the wire. Its expansion at "z" 122 µs: longer than the wire, the CPU never waits for the DMA, busy all the time. At opt-level 3 57 µs: the CPU waits about 45 % of the send, but polling; a bus that waits by interrupt (the Embassy build) gives that time back, in pieces of about 50 µs, 240 times a screen. Only clut_dma with the whole frame leaves the application one free block, the whole send (the author: one strip draws faster, the CPU still busy the whole update).
6. With clut_dma, strips: the expansion gone, and the bus's RGB rows (840 bytes in RGB444, 1,120 in RGB565); the drawing stays, 50.1 ms; a request a strip, 30 a screen; the next strip drawn during the send, about 50 ms an update, not measured.
7. With clut_dma, the whole screen: the frame in RAM; the CPU draws, 31.2 ms, then one request; the send alone, about 25 to 35 ms on the wire, no interrupt but one at the end, the CPU free (the author). The price: the frame, 67,200 bytes at 8 bpp, 33,600 at 4 bpp (240 × 240: 57,600, 28,800); against the strips the RGB rows only saved.
8. The limits: the Tang Nano's `fbmem` 16 KiB, too small for a frame at 4 or 8 bpp. On the STM32G0 only through the Tang Nano 1K ("Open", point 9): the SPI DMA sends the index frame, 8 bits a pixel, 16.8 ms at 32 MHz for 280 × 240; a DMA at most 65,535 transfers, two for 280 × 240.
9. Not measured: only what changed drawn in a kept frame; the menu redraws its dirty rows whole.

### The bugs of the review, agreed

The question (the author): the bugs of docs/minimal-ui-review.md (at `6b42f30`), each checked against the code; all six confirmed, the step of a number wider than the review says.

1. A tap on the title or the status row: the nearest field within half a row pitch takes it. The demo (noto_sc_24, ascent 24, pitch 32): the first field at baseline 80, its bar from row 55; a tap from row 39 down reaches it, the lower part of the title at baseline 48 too. The focus is on the first field when a form is entered: a tap there steps its value at once. The status row the same: a bar may start at its edge. DESIGN.md says both take no tap; the geometry does not hold it. The fix: a tap above the content zone, `(status_tile_rows + title_tile_rows) * 8`, refused before the search; the half pitch kept below it. A bar that reaches a pixel into the title zone (the demo, the template, the round demo: one row) takes no tap there.
2. A number stepped by the keys from the byte, not from the value shown: unsigned 10 to 30 at 255, Up writes 0, Down 254. In range too, the step wraps at the byte before the compare: unsigned 10 to 255 at 255, Up writes 0; signed −10 to 127 at 127, Up writes −128. No form of the repository has such a range. The drag (`step_values`) clamps right.
3. An option: the count narrowed to a byte, 256 options read as 0: Up from 10 goes to 0, Down from 0 panics with overflow checks. A stale index: Down steps it and stays past the options while the drawing shows the first. The drag from the byte too.
4. A choice with a stale index: the drawing shows the first option, the picker opens at the stale index (`enter_form` replays it as Next events).
5. The fix of 2, 3 and 4, one rule, as `ListLine` and `bar_value` already do: the value as drawn first (a number clamped to min and max, an index past the options the first), then the step in `i16` or `u16`, past an end to the other, no narrowing before the compare. The option count wide; 256 options allowed, `sel` a byte.
6. `check()`: a number's range within its format (unsigned and hex 0 to 255, signed −128 to 127); more than 256 options rejected (an option, a choice, a scroll group of a choice); the rows of a scroll group of items checked as items at the top (an option without options, min above max, the range); a user interface without forms rejected.
7. The cursor position past 65,535 stops wraps (a list of 65,535 entries and two fields): left for the review's cursor restoration, a design question (the item and the row saved, not their count).
8. The order: the tap; then 2 to 5; then `check()`. The gate: each bug a failing test first; every frame the same; `cargo test --workspace`, and with `--features clut-dma` for the demo, the oscilloscope and mui_2bpp; DESIGN.md for the tap.

The bugs of the review, done (the tap `d5b8a32`, the steps `d67d409`, `check()` `e3822e6`): each bug a test failing first; every frame the same, the mui_2bpp references too; `cargo test --workspace` and the three crates with `--features clut-dma` passed. The tap: `tests/tap.rs`, the demo's title line and a status row without a title. The steps: `tests/step.rs`, a number out of range and at the end of its byte, an option past its options and of 256, a choice; the drag (`step_values`) from the value shown too. `check()`: `tests/check.rs`, 15 cases; every user interface of the repository passes. DESIGN.md: the tap, the edit from the value shown, the rules of `check()`. The flash of the Nucleo's demo: 104 bytes more at 2 bpp (36,292 to 36,396), 112 at 8 bpp (37,152 to 37,264); `check()` none, at compile time. Not done: a check of a field's bar in the title zone (the test form of `tests/nav.rs` 9 rows in it, its taps there refused); the placement of a scroll group's rows apart (the review); the cursor position, point 7.

### The unused field messages, agreed

The question (the author): the review's "Unused field messages". `Msg` keeps mui's `FormStart`, `FormEnd`, `CursorEnter`, `CursorLeave`; no field acts on them (`send_field`: the buttons, checkboxes, radio buttons and choices act on a select only, a value field on a select, a step or Next and Prev in the edit mode). Each still goes through `message()`: the item resolved, its value read from the state and compared. `FormStart` and `FormEnd` once an item of the form on each form change; `CursorLeave` and `CursorEnter` once a focus change.

1. The four variants dropped; `Msg` the five that act: `CursorSelect`, `ValueIncrement`, `ValueDecrement`, `EventNext`, `EventPrev`.
2. `enter_form` without the loop of `FormStart`; `leave_form` without `CursorLeave` and the loop of `FormEnd`, the screen dirty and the focus cleared kept.
3. `cursor_enter()` keeps the end of the edit mode, `is_mud = false`, its name kept (five callers).
4. `next_field`, `prev_field` and `tap` without their `CursorLeave` and `CursorEnter`; the focus moved as before.
5. Kept: `App::enter`, mui's `FORM_START`, called on its own; `App::changed` for a value changed.
6. The gate: every frame the same; `cargo test --workspace`, and with `--features clut-dma` for the demo, the oscilloscope and mui_2bpp; the flash of the Nucleo's demo at 2 and 8 bpp before and after. No new test: nothing seen changes.

The unused field messages, done (`bafca68`): every frame the same; `cargo test --workspace` and the three crates with `--features clut-dma` passed. `leave_form()` and `cursor_enter()` without the state. The flash of the Nucleo's demo 192 bytes less at 2 bpp (36,396 to 36,204) and at 8 bpp (37,264 to 37,072).

### The cursor restored, the cursor cache dropped, agreed

The question (the author): the review's "Cursor restoration" and "Cursor cache"; is the cache needed, or mui's legacy? A form gone back to is entered with the count of the stops before the focus (`cursor_position()`), restored by as many `next_field()`: the cost grows with the stops, a list's entries each one; past 65,535 the count wraps (the review's bug 6, point 7 of "The bugs of the review"). The cache keeps the cursor of a form left by a goto, four places, the first two searched (`goto_auto()`). In mui_2bpp the cache is never filled (its goto button saves no cursor): a goto always enters at the first field. In u8g2's mui only the goto lists fill it, for the way back to their menu; four places written, two read, mui's own. In the port every goto fills it: a form left by a goto kept, by Back, a choice or an exit not; the second form saved in a place not searched. Used: arm_can_tool's OK, a goto to Main, back on the row Main was left from; `tests/own.rs`, its goto of the test menu to itself (the cache off, `own_screens` the only test failing, no reference of mui_2bpp).

1. The Back stack keeps the place, not the count: the form, the item with the focus, the row and the top row of the scroll group. Restored as it is: no `next_field()` replayed, no `list_len()` a stop; the screen left shown again, its scroll position too (the replay computes the top anew). `cursor_position()` gone, and bug 6 with it.
2. A list that shrank: a row past its end the last row, an empty list its one stop, row 0, as `fit_list()`; the top fitted so the row is in view.
3. The cache dropped: a goto finds its form on the Back stack, the newest first, and enters at the place kept there; else at the first field. arm_can_tool's OK and the test menu's goto to itself as now, within the stack's four forms; one rule, however the form was left.
4. The RAM: a place of the stack a `u8` form, `u16` item, row and top, 8 bytes, as now; the cache, about 44 bytes of `Menu` on a 32-bit target, gone.
5. Kept: `Menu::goto(page, field)` replays its field (a byte); a choice's screen opens by replaying the option's index, at most 256 (its fields may be radio buttons, not a scroll group).
6. The gate: every frame the same, `own_screens` too; a frame changed, stop and show it. New tests: the review's list of 65,535 entries and an exit after it, back on the exit; Back to a scrolled list, the same top; a list shrunk, its last row; arm_can_tool's OK, back on Main's row; a restore, `list_len()` called a fixed number of times, not an entry each. `cargo test --workspace`, and with `--features clut-dma` for the demo, the oscilloscope and mui_2bpp; the flash and the RAM of the Nucleo's demo before and after; DESIGN.md on the cursor kept.

The cursor restored, done: the four tests failing first (the review's 65,536 fields, `list_len()` 1,007 times on a restore, a goto to a form left by a choice, the top row left), two more as they were (a list shrunk, the OK); `tests/restore.rs`. 66 of the 708 frames of `own_screens` changed, shown and blessed (the author): 3 the view of a scroll group as left, not the top the replay computes; 21 the goto of form 14 to itself, its focus kept (the cache had the form in a place not searched: the first field); 42 the Back buttons of form 15 after it, the Back stack carried over from form 14. No frame of mui_2bpp changed; `cargo test --workspace` and the three crates with `--features clut-dma` passed. The Nucleo's demo: flash 256 bytes less at 2 and 8 bpp (36,204 to 35,948; 37,072 to 36,816); `Menu` 172 to 128 bytes; the stack at the start 2,624 to 2,560 at 2 bpp, 4,092 to 4,036 at 8 bpp; the menu's stack 848 and 892, the same. DESIGN.md: Back at the place left, a goto at the place kept on the Back stack. OVERVIEW.md's `Menu` of arm_can_tool on the AT32F405, 176 bytes, not measured anew.

### The text of a field measured once, agreed

The question (the author): the review's "Repeated text measurement". `field()` (menu/items.rs) measures the text for its bar, lays the field out again with the caller's width `tw` for the text's place, and writes the text. A list line measures first for `tw`: `list_text()` three times a draw; a button, an option, a choice take `tw` from `font.text_width()`, their text walked three times; a list choice and the others twice. `tw` and the width measured are the same (the pen's `Run` ends as `Font::text_width()`); `layout()` places the text by it only for a centred button and the right-aligned option and list line. The passes multiply it: at 2 bpp a line of 4 tile rows in passes of 2, 6 calls; at 8 bpp in strips of 8 rows, 12.

1. `field()` measures once and lays out once by that width: the bar and the text's place from one layout. Its argument `tw` dropped; the list line's `measured()` and the `font.text_width()` of the button, the option and the choice gone.
2. A list line: `list_text()` twice a draw, 4 at 2 bpp, 8 at 8 bpp in strips of 8; a text of the forms walked twice.
3. Two the floor without a buffer: the bar drawn before the glyphs blended on it, a right-aligned text placed by its width before its first glyph. The text kept in RAM, or its width kept across passes and strips: state in `Menu`, not taken.
4. As they are: `control()` (checkboxes, radio buttons, the rows of a choice or a list group), a measure and a write; a `Text`, its label measured, the state's text written once.
5. The gate: every frame the same (the widths equal: a frame changed is an error); a test counting `list_text()` for a list line shown, at 2 and 8 bpp, failing first; `cargo test --workspace`, and with `--features clut-dma` for the demo, the oscilloscope and mui_2bpp; the flash of the Nucleo's demo at 2 and 8 bpp. The time not measured: it is that of the application's `list_text()`.

The text of a field measured once, done: `tests/written.rs`, the calls of `list_text()` for a list line over a whole screen, failing first: at 2 bpp 6 to 4 (passes of 2 tile rows), with clut-dma 12 to 8 (ping-pong, passes of one), at 8 bpp 12 to 8 (strips of 8). Every frame the same; `cargo test --workspace` and the three crates with `--features clut-dma` passed. The flash of the Nucleo's demo: 48 bytes less at 2 bpp (35,948 to 35,900), 64 at 8 bpp (36,816 to 36,752).

### The oscilloscope on the Sunton, agreed

The question (the author): the oscilloscope on the ESP32-C3, the Sunton, for the frames a second on RISC-V. Its layout, 280 × 240 with a column of fields at x 208 to 264, does not fit the round 240 × 240 glass. The ESP32-C6 dropped (the author).

1. A round layout in three bands, the widest rows of the circle for the graph: at the top T/div and V/div side by side, baseline 48; the graph rows 64 to 175, 112 high, the whole width, 240 samples; at the bottom Run and the fps side by side, baseline 208. No labels: the values say what each field is ("2ms", "1V", the check's text "Run"). Every field on tiles of its own; nothing over the graph. The places checked on the PC against the circle, in a PNM shown to the author before the flash.
2. `scope.rs`: the layout (the screen, `GRAPH_W`, `GRAPH_H`, the items) in two blocks, by `#[cfg(feature = "round")]`; `VDIV_MUL` from the graph's height, 1V filling 112 rows as it fills 240. The tests, the example and the STM32G0 and AT32F405 without the feature: the landscape layout, their references the same. The example gets the feature `round`, for the PNM.
3. `boards/esp32c3`: the feature `picture`, as the STM32G0's: minimal-draw, the oscilloscope's fonts and theme, the console read without waiting while running, a frame, the trace's rows sent, the fps once a second; `g` the whole picture; touch as navigation, as the demo; at 8, 4 and 2 bpp by `bpp8` and `bpp4`.
4. The gate: `cargo test --workspace`, and the oscilloscope with `--features clut-dma`, the references the same; the PNM of the round layout at 8, 4 and 2 bpp; on the Sunton the whole picture (`g`) and the frames a second at 1V, 2V and 5V at the three depths, in OVERVIEW.md, a section of its own: the trace spans fewer rows than in 280 × 240, the rates not one for one.

The oscilloscope on the Sunton, done: the round layout as agreed, the bottom row at baseline 200 (at 208 the fps's descent reached the glass's edge), the fps at x 144 (at 136 it touched Run's bar); the graph's place `GRAPH_Y` in the samples and the rows, the picture drawn in the screen's coordinates; `g` on the Sunton the graph's rows, 64 to 175. `cargo test --workspace` and the oscilloscope with `--features clut-dma` passed, the landscape frames the same; on the model, five frames sent against the whole screen drawn anew, the same. On the Sunton: a whole screen 35.4 to 36.6 ms, the whole picture 20.4 to 22.1 ms, 45 to 50 frames a second at 1V, 64 to 70 at 2V, 87 to 94 at 5V (OVERVIEW.md). A fault found: running, the panel froze once (the author), the board's state going on, its frames counted and sent; on the blocking bus never. The DMA bus held CS low for good; a clock edge slipped and the panel had no CS edge to find the bytes' boundary again. CS now by the SPI, low for each transfer (`with_cs`): the times the same. Not seen again in a run of 23 minutes before the change: the cause likely, not proven; esp-hal waits for the SPI idle before DC changes, so not a command read from pixels.

### clut-dma at 4 and 8 bpp, the preparation, agreed

The question (the author): a 4 and 8 bpp mode in clut_dma, made by a prompt in a session of its own in `~/src/clut-dma`; minimal-ui's 4 and 8 bpp prepared for it, as 2 bpp has clut_dma. The priority (the author): the hardware over the firmware, the firmware over the software. clut-dma decides its registers by the FPGA's resources in synthesis and the maximum clock, as minimal-ui decides by RAM, flash and CPU. minimal-ui proposes, clut-dma decides, minimal-ui adapts. The RTL, the software engine on the Tang Nano and the model on the PC give the same pixel bytes.

1. The needs and the proposal, a document for the prompt, `docs/clut-dma-4-8bpp.md`. The needs: strips from x 0 the whole width; 4 and 8 bpp; RGB444 and RGB565; CLUTs of 16 entries, and 64 with the inks; ping-pong of two strips; the CLUT in flash. Not needed: a start at any pixel, a CLUT of 256 entries, a tile map. The proposal: `IndexRequest` and `Bus::start_index()` as they are (`minimal-display`). The spec of the bytes, for clut-dma's own reference (`tb/ref.c`), two models made apart: at 4 bpp the high nibble the first pixel, at 8 bpp a byte a pixel; the CLUT a halfword a colour, little endian, at RGB444 its low 12 bits; on the wire RGB444 R0G0 B0R1 G1B1, RGB565 two bytes a pixel, the high byte first; the width even, the stride a multiple of 4. The figures: the software expansion measured, the bus budget ("clut-dma"). A proposal, not a decision.
2. The vectors: `examples/rtl_requests.rs` at 4 and 8 bpp, requests of the demo menu by `IndexRequest`, RGB444 and RGB565, each with the bytes `expand_index()` sends; in the format of clut-dma's testbench (`mem.hex`, `tests.txt`, `expected.txt`), a value of `format` for each depth proposed, a bit field as its bits 2 and 3; other values clut-dma's choice, the files then converted; `docs/measuring.md` names them. The 2 bpp vectors the same. The realistic traffic from minimal-ui; the worst cases (a colour a pixel, narrow requests, every index) by clut-dma's own `ref.c`.
3. The reference on the wire. The Tang Nano 20K at `bpp4` and `bpp8` in software, as the other boards (`STRIP`, the strips; the pins, the clocks, the panel and RGB444 unchanged); the Cortex-M1, the GoRV32 if it fits. The demo's keys captured with clut-dma's `sigrok/` (`~/src/clut-dma/sigrok`, its place: the author), read only from here; a change of `sigrok/` asked of the author. The same keys on the PC: the bytes the model of the controller receives, a dump in the lines of `sigrok/decode.sh` (`CASET(2A):  00 00 00 EF`), so a capture and a dump compare by `diff`, `sigrok/` unchanged; the start-up and the clear of the RAM left out.
4. The prompt, written here last, moved to `~/src/clut-dma` by the author; the form of the 2 bpp prompt (`~/src/clut-dma.OLD/prompts/1-clut-dma.md`): where the work stands, decided, minimal-ui's proposal (points 1 to 3), first the interface with its cost in synthesis and its maximum clock, then a stop for the author's word; after agreement the RTL, the testbench, the formal proofs, the synthesis, the board; verified against the vectors and the reference on the wire, the 2 bpp mode unchanged; what goes back to minimal-ui: the registers decided.
5. After clut-dma's decision, not before: the Tang Nano bus's `start_index()` by the registers; `tests/pass.rs`, the rules of an index request.
6. The gate: `cargo test --workspace`, the 2 bpp vectors and frames the same; the Tang Nano at `bpp4` and `bpp8`: its pixels checked on the wire, the capture and the dump of the PC the same bytes (the board has no `stream` for `tools/board_check.py`); its times, RAM and stack measured, the baseline for clut_dma.

Points 1 and 2 done (`340aa21`, `a68a526`). Point 3 done on the Cortex-M1: the features `bpp4` and `bpp8` of `boards/tang_nano_20k`, `examples/wire.rs`, the method in `docs/measuring.md`. The keys `hsnnhnsuthr`, strips of 8 rows, software, RGB444: the capture and the dump of the PC the same bytes for every key, at 4 bpp (11 of 11) and at 8 bpp (`nnpstr`, 6 of 6); at 2 bpp with clut_dma, a refresh. The times, 54 MHz: a whole screen 72.5 ms at 4 bpp, 72.0 ms at 8 bpp; the settings form 77 to 82 and 75 ms; a focus move 21 to 25 and 20 ms.

Two faults of the RAM of the soft cores, found on the way:

- The Cortex-M1's DTCM: a write changes a bit of the word before it, by its data (`0x20000488`, bit 0, cleared by the write of `0x2000048C`). Random data through openocd, 32 KiB: 1 to 6 bytes wrong a run, each a bit, at addresses ending mostly in `80`, `88`, `C0`, `C8`; uniform patterns and the address test find nothing. Two CMSIS-DAP probes (the arm can tool, the XV-Link), 100 kHz to 4 MHz, word by word: the same. The bitstream of clut-dma's `6217343` the same. Each load of the firmware has a byte wrong (a glyph of the font: two pixels of "19200" wrong on the wire); `verify_image` finds it, `mwb` corrects it. clut-dma's to decide.
- The GoRV32: a store to its On-Chip RAM can change a bit of a word stored a moment before. openocd's random data passes on 32 and 64 KiB; btest, stores by the core (bytes, halfwords, words, ascending and descending, read back at once and after the pass), does not: 892 to 3,784 wrong bytes a run, in the descending passes only, in every configuration, 64 KiB with all ports, 32 KiB, the IP with UART1 alone. The same program on a block RAM on the AHB slave port: none. The block RAM alone, the passes by a state machine without a CPU: none in 409 rounds. So the fault lies in the IP's path to its On-Chip RAM, encrypted. Its traces: at 4 bpp in 32 KiB the hang in the settings form, the language option written over and over; at 4 bpp in 64 KiB the pixel (232, 57) grey `AAA` for the background `EEE` (strip byte 236, `0x400077EC`), in the four keys of the settings form, the same in two runs; the strip moved to `0x4000C000` hid it, by luck. The workaround: clut-dma's `fpga/tang_nano_20k_riscv_fbmem`, the ARM build's fabric on the GoRV32: fbmem, 16 KiB on the AHB slave port, holds `.bss`, the stack, the cluts and the strip; the On-Chip RAM, 64 KiB, the code and the constants, only read (`memory-rv.x`). fbmem passes btest; a store a cycle faster than to the On-Chip RAM, a load a cycle slower. The walk, 42 keys, strips of 8 rows: 2 bpp with clut_dma and in software, 4 and 8 bpp in software, the same bytes as the PC, every key; Chinese, clut_dma and software the same panel RAM. A whole screen, 24 MHz: 59.5 ms with clut_dma, 133.7 ms at 2 bpp in software (129.2 in 32 KiB), 124.0 ms at 4 bpp, 125.1 ms at 8 bpp. The material for Gowin: `gorv32-ram-fault/`.

### clut-dma at 4 and 8 bpp, done

clut-dma's `main` (`567cd42`, not yet pushed) has the 4 and 8 bpp modes as proposed: DEPTH in CTRL 7:6, the CLUT's address by OR, the vector format; added there, ERR instead of DONE and the 16 MiB rule. minimal-ui after it, by clut-dma's prompt (`minimal-ui-clut-dma-align-prompt.md`): the CLUTs of 4 and 8 bpp placed, aligned to their size rounded up (`f3722b3`); BPP2 named DEPTH (`65105f6`); `start_index()` in the Tang Nano's bus, two strips in ping-pong (`0e84e72`). minimal-ui's vectors through clut-dma's testbench: 2,998 tests, 0 errors, with and without the cache. On both cores, 4 and 8 bpp by clut_dma: the bytes on the wire the PC's in every key of the 43-key walk (`tools/fpga_wire.py`). A whole screen within 3 ms of the wire: the Cortex-M1 26.7 to 28.3 ms against 72 in software, the GoRV32 59.1 to 59.3 against 125 (OVERVIEW.md). minimal-ui is pushed only after clut-dma's `main`.

## Agreed

1. minimal-ui stays as the repository is now, up to the menu step (Agreed 14); the README is to be cleaned up.
2. Rust is the main platform: `minimal-draw` replaces DRAW-PLAN.md; minimal-ui's menus ported to 4 and 8 bpp on it, and the primitives an instrument needs ("The port of minimal-ui to 4 and 8 bpp"). Integer only; the depth and the frame's size constants at compile time; the pixels expanded in software, or by clut-dma.
3. LVGL an optional second consumer, for platforms with more RAM, flash and CPU: a renderer for LVGL in C, by CLUT lookups only, the CLUT computed at build time.
4. The use case: instruments, a menu and a graph, text over the graph.
5. A pixel is a plain CLUT index. An ink is a CLUT index, the full colour, of two kinds: anti-aliased, 3 consecutive indices in the order full, 2/3, 1/3; solid, the index alone, at the coverage 2/3 and 1. Between inks the last write wins; within an anti-aliased ink the higher coverage, the lower index. `minimal-draw/src/ink.rs`: `Ink::aa`, `Ink::solid`, `Ink::index`.
6. The graph belongs to the application, drawn by `minimal-draw`'s primitives; with LVGL, outside LVGL.
7. 8 bpp; 4 bpp for screens of few colours.
8. Text coverage: 2 bits.
9. The first instrument: a two-channel oscilloscope, the layout above.
10. Tried first on minimal-ui's menus and the oscilloscope, on the STM32G0 and the Sunton; LVGL examples and open source designs later, for the second consumer.
11. Licence: the goal is MIT-0, as minimal-ui.
12. The way of working: one primitive at a time, added, measured, shown, asked ("The way of working").
13. The frame: `Frame<BPP, W, H>`, the depth and the size constants at compile time; a strip a `Frame`, its first row `y0` at run time; the writes the frame's methods, at 4 bpp a byte read and written once for its two pixels ("Step 1, the drawing layer, proposed").
14. minimal-ui generic over the depth: one crate for the menu at 2, 4 and 8 bpp, 1 bpp possible; the display layer shared, `minimal-display` ("Step 4, the menu, agreed").

## Open

1. Popups over the graph: designed without popups by preference; a popup message as a region of the popup's own, the graph split into four rectangles, dimmed by a second CLUT ("Rows and columns: the drawing model, proposed", point 8).
2. Regions: one CLUT for the whole screen as a rule, in most uses; a CLUT per region possible, the exception (the proposal above).
3. The LVGL features left out: the list above is a proposal.
4. 4 bpp in clut-dma: an instrument fits in 4 bpp ("8 bpp or 4 bpp"). The path of the 8 bpp mode serves: the word loaded with the bytes swapped, then shifted out from the top, 4 bits a pixel instead of 8. The left pixel lies in the high bits, as in LVGL's I1 to I8 and in clut-dma's bitmaps. A CLUT of 16 entries: 32 bytes, aligned at 32 bytes. Decided: 4 and 8 bpp go into clut-dma once the port has landed; the work in clut-dma's own sessions.
5. The place of the plan and the code: a new repository, or inside clut-dma; and a name. The engine does not depend on clut-dma: a new repository fits better.
6. The tool for the CLUT and the inks: C or Python.
7. pillScopePlus as the base of the oscilloscope.
8. The NanoVNA and tinySA screens in the test set, GPL code kept out.
9. clut-dma on the SPI bus, the Tang Nano 1K: the proposal above; the pins and the clocks to agree.
10. The Rust side: the crate proposed above, and the name; embedded-graphics as the base; LVGL through lvgl-rust or oxivgl, or a widget library in Rust, or minimal-ui for the menus. The engine is written once, in C; Rust applications use the engine through lvgl-rust or oxivgl. A crate in Rust is a later, separate decision.
11. The send, in the full-frame mode. The graph region is sent by the application, after each trace update; the menu region by LVGL's flush. A write to rows being sent tears the image: the trace writes wait for the send of the rows, or the tearing is accepted. The CPU is free during a send for sampling and computing, not for writing the frame. With clut-dma, one request and one interrupt at the end tell the application when the rows may be written again.
12. Instruments on 8 to 32 KiB: the format with a renderer of the engine's own, without LVGL, in I8 strips; or left to minimal-ui and the tile plans.
13. The route: A, minimal-ui at four layers, or as SVGA per region; or B, LVGL with the engine ("Two routes, compared").
14. The drawing model: passes per region, rows or columns, or a full frame buffer per board ("Rows and columns: the drawing model, proposed"). The strip width of the graph: 8 or 16 columns.

## To check

1. LVGL with the software renderer off: some widgets or the label code may still call `lv_draw_sw_*`.
2. The display colour format, and the direct render mode with a frame of 8 bits. I8 puts a palette of 1024 bytes at the head of the buffer. L8 (one byte per pixel, no palette) avoids the palette; the draw unit reads the bytes as indices.
3. LVGL's RAM and flash with the draw unit and a full I8 frame, on the STM32G0B1.
4. The CPU share of the software expansion on the STM32G0B1: measured ("The software expansion measured"). The criterion of a share under about 10 % dropped (the author): the case of the 4 and 8 bpp mode is the CPU and the RAM left to the application, not the frame rate.
5. The bus load of the 8 bpp mode in clut-dma's simulation: worst-case content (random indices) and typical content (an instrument screen); the CLUT in RAM and in flash at 2 and 5 wait states; a CPU competing for the bus.
6. pillScopePlus: the display, the RAM, the screen.
7. EMBO (MIT): whether the display is on the PC. DLO-138: the licence.
8. On the STM32G0B1 and the ESP32-C3: the software expansion of a whole I8 frame; LVGL's RGB565 partial redraw of `chart_series`, as the baseline; the engine's trace update.
9. DMA2D: the throughput, not stated in the reference manuals.
10. The Tang Nano 1K: the GW1NZ-LV1's resources against Gowin's datasheet; a synthesis of the bridge, the LUTs and the timing of the output side at about 62.5 MHz; the panel's highest working SPI clock; the state of the GW1NZ's pins during configuration (weak pull-up or high impedance); whether DONE reaches a pin of the Tang Nano 1K; the time from power-up to a complete configuration.
11. The CH32V307: the SRAM configurations against flash, the core, the highest SPI clock. The STM32U575: the highest SPI clock (the datasheet's electrical characteristics). The CH32V307: the flash without wait states at 128 KiB of SRAM, beside LVGL and the fonts. The GW1NZ-LV1: the core supply. The prices, again, before a decision.
12. The Rust crates: incised-text (the blending of 2-bit glyphs on embedded-graphics), embedded-charts (drawing into the frame), lvgl-rust and oxivgl (the draw unit of the plan from Rust), mipidsi (RGB444), Slint's terms for embedded use.

## The first step of the LVGL consumer

The optional LVGL work (Agreed 3), after the Rust port. In three parts:

a. Done: the PC program (`clut-engine-proto/`): the CLUT from the layout, two crossing Wu traces, a grid, text in two colours, each written into the layer's own bits. Tested: the compositing exact against a reference with 2-bit coverage; a layer removed by clearing the layer's bits; strips of rows and columns equal to the whole frame. Reported: the loss of 2-bit coverage against full precision, and the reads of clut-dma.

b. The integration spike: LVGL 9 with the draw unit registered and `LV_USE_DRAW_SW` off, `chart_series` and a label rendered; every task type the unit does not draw accepted and dropped; any remaining call to `lv_draw_sw_*` reported.

c. The inks per glyph: the label colour, the recolour colours and the selection colours in the ink table.

No board needed.

## The sources

- LVGL (`~/src/lvgl`): `src/draw/lv_draw_private.h` (the draw callbacks), `src/draw/sw/blend/` (the blend targets: I1 is the only indexed target), `src/image/lv_bin_decoder.c` (indexed images to ARGB8888), README.md (RAM and flash).
- clut-dma (`~/src/clut-dma`): `rtl/README.md` (the modes, the reads per tile), LOG.md (the Tang Nano 20K, software against clut_dma).
- [LVGL forum: add oscilloscope waveform view](https://forum.lvgl.io/t/add-oscilloscope-waveform-view/7600)
- [NanoVNA, ttrftech](https://github.com/ttrftech/NanoVNA), `plot.c`
- [tinySA](https://github.com/erikkaashoek/tinySA), `plot.c`
- [pillScopePlus](https://github.com/tvlad1234/pillScopePlus)
- [EMBO](https://github.com/parezj/EMBO)
- [DLO-138](https://github.com/ardyesp/DLO-138)
- [EEWorld: Air32 handheld oscilloscope with LVGL](https://en.eeworld.com.cn/Reference_Designs/detail/96769), binaries only
- The DMA2D chapters: [RM0456, STM32U5](https://docs.dirba.io/rm0456-stm32u5/20-chrom-art-accelerator-controller-dma2d/), [RM0468, STM32H72x/73x](https://docs.dirba.io/rm0468-stm32h723-733-725-735-730/18-chrom-art-accelerator-controller-dma2d/), [RM0385, STM32F74x/75x](https://docs.dirba.io/rm0385-stm32f75-74/09-chrom-art-accelerator-controller-dma2d/)
- Prices: [LCSC, GW1NZ-LV1QN48C6/I5](https://www.lcsc.com/product-detail/C5799569.html), [LCSC, CH32V307VCT6](https://www.lcsc.com/product-image/C2943979.html), [LCSC, CH32V203C8T6](https://www.lcsc.com/product-image/C3001172.html), [LCSC, STM32U575CIT6Q](https://www.lcsc.com/product-image/C5271011.html), [LCSC, STM32U575CIU6Q](https://lcsc.com/datasheet/lcsc_datasheet_2309061518_STMicroelectronics-STM32U575CIU6Q_C5271013.pdf), [DigiKey, STM32U575CIT6](https://www.digikey.sg/en/products/detail/stmicroelectronics/STM32U575CIT6/18085388)
- [ST, STM32U575 datasheet](https://st.com/resource/en/datasheet/stm32u575zg.pdf)
- crates.io: [embedded-graphics](https://crates.io/crates/embedded-graphics), [mipidsi](https://crates.io/crates/mipidsi), [nano9_raster](https://crates.io/crates/nano9_raster), [incised-text](https://crates.io/crates/incised-text), [embedded-charts](https://crates.io/crates/embedded-charts), [embedded-plots](https://crates.io/crates/embedded-plots), [lvgl-rust](https://crates.io/crates/lvgl-rust), [oxivgl](https://crates.io/crates/oxivgl), [lvgl](https://crates.io/crates/lvgl), [rlvgl](https://crates.io/crates/rlvgl), [qingui](https://crates.io/crates/qingui), [mirui](https://crates.io/crates/mirui), [buoyant](https://crates.io/crates/buoyant), [embedded-gui](https://crates.io/crates/embedded-gui), [slint](https://crates.io/crates/slint), [wavegraph-ui](https://crates.io/crates/wavegraph-ui), [fm1-graphics](https://crates.io/crates/fm1-graphics), [denise-render](https://crates.io/crates/denise-render)
