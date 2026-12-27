# The common interface of the primitives: a proposal

The document proposes one interface for the shapes of `primitives/`. The proposal is for discussion. No code follows before agreement.

## The limits

The author set the limits for every shape:

1. The frame holds 8 bits a pixel. A colour lookup table (CLUT) expands each pixel to RGB565, RGB444 or RGB666.
2. No floating point.
3. Limited RAM, but more than minimal-ui uses.
4. The shape runs on the ESP32-C3 (RISC-V).
5. Tentatively, the shape runs on the STM32G0, perhaps slower.

Every shape is tested on hardware and measured: the Sunton ESP32-2424S012 (ESP32-C3) and the Nucleo-G0B1RE (STM32G0B1). A shape too slow, or with too much RAM or flash, is rewritten. For a shape beyond the hardware, the author decides whether the shape is dropped.

The pixel byte: the colour pair in the high nibble, the level in the low nibble. A pair is a foreground and a background. Level 0 shows the background, level 3 the foreground, levels 1 and 2 the mixtures between. The ring also has 15 levels.

## The problem

Each shape has a different entry point today:

| Shape | Entry point | Order of the pixels |
|---|---|---|
| `Ring` | `row(y, row)`: one row | rows, each row walked from the row before |
| `Line` by rows | `rows(buf, stride, height)` | rows, from any first row |
| `WuRing` | `draw(buf, stride, height, upper, lower)` | rows from the centre outward, two mirrored rows at a time |
| `Line` by Murphy's walk, Celis, the Bézier | `murphy(…)`, `draw(…)` | single pixels, in the order of the walk |
| `Dial` | `paint(fb, box)` | the pixels of a box; only the pair nibbles rewritten |

Three parts are missing from every entry point:

1. A clip window. The shapes clip only to the buffer.
2. An origin. The shapes draw in the coordinates of the buffer.
3. A rule for overlap. `put` keeps the higher level, so the edge of a shape vanishes over the inside of an earlier shape of another pair.

## The proposal

### 1. The target

One type holds the buffer and the rules of a write:

```rust
pub struct Rect { pub x0: i32, pub y0: i32, pub x1: i32, pub y1: i32 } // inclusive, as dial::Box

pub struct Target<'a> {
    buf: &'a mut [u8],
    stride: usize,
    origin: (i32, i32), // screen position of buf[0]
    clip: Rect,         // screen coordinates
}

impl Target<'_> {
    pub fn run(&mut self, y: i32, x0: i32, x1: i32, ink: u8);       // full pixels, level 3
    pub fn edge(&mut self, y: i32, x: i32, level: u8, ink: u8);       // a partial pixel
}
```

A shape gives screen coordinates. The target subtracts the origin, clips to the window, and writes. A run clips both ends; an edge pixel needs one test. A full frame has origin (0, 0) and the screen as window. A band has the band's first row as origin.

### 2. The rule of overlap

Two rules are possible.

**Rule A, a fixed pair per shape.** The shape names a pair. An edge pixel of the same pair keeps the higher level, as `put` today. An edge pixel of another pair replaces the old pixel when the level is above 0. The pair of a shape drawn over another shape is planned as "shape over the shape below". Over the bare background the same pair shows the wrong mixture on the edge pixels.

**Rule B, an ink and a table of pairs.** The shape names an ink, at most 16 inks. A table maps (ink, ink below) to a pair, 256 bytes. The ink below is read from the old pixel: the pair's foreground at levels 2 and 3, the pair's background at levels 0 and 1. An edge pixel over the same ink keeps the higher level. A run writes the pair (ink, background) at level 3. At level 3 the background does not show, so a run needs no read. The cost: one read and one table lookup per edge pixel.

Both rules need the shapes drawn back to front. The proposal: rule B, measured against rule A on both boards.

### 3. The shapes

One trait for every shape:

```rust
pub trait Shape {
    /// The pixels the shape may touch.
    fn bounds(&self) -> Rect;
    /// The rows y0..=y1 into the target, in increasing y.
    fn rows(&self, y0: i32, y1: i32, t: &mut Target);
}
```

A row may hold several runs and edge pixels: the ring two runs, a polygon even-odd many. A shape calls `run` and `edge` in any x order within a row.

The trait is called once per shape and window. `run` and `edge` are methods of the one concrete `Target`, inlined. The cost of `dyn Shape` is one indirect call per shape per window, not per row or per pixel.

The start at row y0:

- `Line` by rows starts at any row already: one division per edge and threshold at the first row.
- `Ring` walks the extents of a row from the row before. The walk goes both ways, so `Ring` starts at any row. The first row costs one longer walk.
- `WuRing`, Murphy's walk, Celis and the Bézier are not drawn by rows. The proposal: each of the four draws the whole shape on every call, and the target drops the rows outside the window. u8g2 draws every shape once per page in the same way (tools/rusty-u8g2). A full frame makes one call per shape, so the cost is the cost of today.

### 4. The repaint of a box

A touch changes a small part of the screen. The repaint of a box:

```rust
pub fn repaint(t: &mut Target, b: Rect, shapes: &[&dyn Shape]);
```

The box is cleared to the background. Every shape whose bounds meet the box draws the rows of the box, clipped to the box. The box is then expanded through the CLUT and sent. The repaint generalises the boxes of the dial (`Dial::boxes`, `Dial::paint`). The dial keeps the faster path of the pair nibbles for a change of the arc alone.

### 5. Bands

A band is a window of whole rows with the origin at the band's first row. A frame of 8 bits a pixel fits both boards up to 320 × 240 (76800 bytes): the STM32G0B1 has 144 KiB of RAM (`clut-engine-proto/g0b1/g0b1.ld`), the ESP32-C3 313 KiB of DRAM (the linker script of esp-hal 1.2.3). Bands are needed only for larger screens, or for parts with less RAM. The interface supports bands, but no band code is planned before a board needs bands.

### 6. Not in the first version

Regions, the combination of shapes as masks, come later. The trait of rows allows regions: union by the higher level, intersection by the lower level, difference by min(a, 3 − b). Regions need a buffer of one row per operand.

### 7. The measurement before the change

`Ring` and `Line` by rows, through `Target` with rule A and with rule B, against the direct writers of today, on the Nucleo and on the Sunton. The same frames by checksum. The bound of acceptance, set before any code: at most 5 % slower; the growth of flash stated in bytes.

## The comparison with the established libraries

| | u8g2 | LVGL, software renderer | embedded-graphics 0.8.2 | rusty-quickdraw | primitives, proposed |
|---|---|---|---|---|---|
| Coverage of a pixel | 1 bit; 2 bits in mui_2bpp | 8 bits of opacity | 1 colour, no anti-aliasing | 1 bit | 3 levels; 15 in the ring |
| Output of a shape | horizontal and vertical lines | per row a buffer of opacity, the masks applied, then blended | an iterator of pixels; `fill_contiguous`, `fill_solid` | runs per row (`Shape::visit_spans`) | runs and edge pixels per row |
| Colour | draw colour 0, 1, 2 (XOR) | any colour, blended; blend modes | the colour type of the target | 8 boolean transfer modes, 8 × 8 patterns | a pair of the CLUT |
| Clip | a clip window | a clip area per draw task | `clipped`, `cropped`, `translated` | a clip and a visibility mask of any shape | a window and an origin |
| Bands | pages of tile rows; every shape drawn on every page | partial render buffers | none | none | a window of rows |
| Overlap | the last write wins | blended | the last write wins | by transfer mode | rule A or rule B |

Sources: LVGL `src/draw/sw/lv_draw_sw_fill.c` (the row buffer filled, `lv_draw_sw_mask_apply`, then `lv_draw_sw_blend`) and `lv_draw_sw_mask.c` (masks of line, radius, angle, fade, map); embedded-graphics 0.8.2 `src/draw_target/mod.rs` and `src/primitives/`; rusty-quickdraw `src/geometry.rs`, `src/bitmap.rs`, `src/region.rs`; u8g2 through `tools/rusty-u8g2`. The rendering of LVGL's partial buffers and of u8g2's colour modes is described from the headers, not from a measurement.

The closest design is rusty-quickdraw: shapes as runs per row, with clip and regions built on the runs. The difference: the edge pixels with their levels. LVGL makes the same row-by-row pass with 8 bits of opacity and true blending; the CLUT replaces the blending by a lookup, so the overlap needs a rule. No speed of the proposal against the libraries is measured.

## Questions for the author

1. Rule A or rule B for overlap, or both measured first?
2. The four shapes not drawn by rows (`WuRing`, Murphy's walk, Celis, the Bézier): drawn whole on every call, as proposed, or rewritten by rows?
3. Bands: a requirement now, or only when a board needs bands?
4. The bound of acceptance: at most 5 % slower than the direct writers?
5. Rect inclusive, as `dial::Box` and `fill`, or half-open, as rusty-quickdraw?
