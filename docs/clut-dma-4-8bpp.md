# clut_dma at 4 and 8 bpp: what minimal-ui needs, what it proposes

## As built

clut-dma's `main` (`567cd42`) has the 4 and 8 bpp modes. minimal-ui uses
them on the Tang Nano 20K: `start_index()` of `boards/tang_nano_20k`.

- Adopted as proposed: the depth a field DEPTH, CTRL bits 7:6 (0 1 bpp,
  1 2 bpp as BPP2 before, 2 4 bpp, 3 8 bpp); the CLUT's address its base
  ORed with the index; the vector format of the testbench, the depth in
  bits 5:4.
- Added by clut-dma: ERR instead of DONE when a read fails or an address
  crosses a 16 MiB boundary, the request still sending all its pixels; a
  bitmap must not cross a 16 MiB boundary.
- The registers: clut-dma's `rtl/README.md` is the reference, not copied
  here.
- Checked: minimal-ui's vectors through clut-dma's testbench, 0 errors,
  with and without the cache; on both cores the bytes on the wire the same
  as the PC's, every key of the walk; the times in OVERVIEW.md.

What follows is the proposal as it was made.

minimal-ui draws its menus at 2, 4 and 8 bits a pixel. At 2 bpp clut_dma
expands the colours on the Tang Nano 20K. At 4 and 8 bpp the expansion is
software: `expand_index()` in `minimal-display`. This document is
minimal-ui's input to a 4 and 8 bpp mode of clut_dma.

The order of priority: the hardware over the firmware, the firmware over
the software. clut-dma decides its registers by the FPGA's resources in
synthesis and the maximum clock. minimal-ui proposes and adapts. What
follows is a proposal, not a decision.

## How minimal-ui draws at 4 and 8 bpp

- The screen in strips of `STRIP` pixel rows, 8 by default, set at build
  time. A strip is a frame of CLUT indices, the whole width of the screen,
  `W × BPP / 8 × STRIP` bytes.
- A strip drawn, then sent: the window set (`2A`, `2B`, `2C`), then the
  request. With two strips in ping-pong, the next strip is drawn while the
  engine sends the one before (`Display::send_strip()`).
- Only the rows that changed are sent: a focus move sends some strips, a
  whole screen all of them, 30 at 240 rows.
- A pixel is a plain CLUT index. No tile map at 4 and 8 bpp.
- The CLUTs are statics of the build, in flash: `clut_4()`, 16 entries;
  `clut_8_with()`, 64 entries and the application's inks after them
  (`minimal-ui/src/clut.rs`). A theme has a light and a dark CLUT; each
  request names its CLUT. With the feature clut-dma placed as the 2 bpp
  cluts (`place!`): in the section `.clut`, aligned to the size rounded up.

| | 4 bpp | 8 bpp |
|---|---|---|
| a strip of 240 × 8 | 960 B | 1,920 B |
| two strips, ping-pong | 1,920 B | 3,840 B |
| a strip of 280 × 8 | 1,120 B | 2,240 B |
| the CLUT | 16 entries, 32 B | 64 entries and the inks, 128 B and 2 B an ink |

## What minimal-ui needs

1. 4 and 8 bits a pixel.
2. RGB444 and RGB565 on the wire.
3. A request of a whole strip: from pixel column 0, the whole width of the
   screen, `STRIP` rows.
4. A stride: the bytes from a pixel row to the next. In a strip the stride
   is the row's bytes; a multiple of 4 for the widths of the boards (240,
   280).
5. The CLUT read in place, from flash or RAM, named by each request.
6. A request started, then the CPU free; an end the firmware can wait for,
   so that ping-pong of two strips works.

## What minimal-ui does not need

- A start at any pixel column: the strips start at column 0.
- A width that is not even.
- A CLUT of 256 entries: 16 at 4 bpp, 64 and a few inks at 8 bpp.
- A tile map at 4 and 8 bpp.
- A request of a whole frame: the Tang Nano's display memory (16 KiB on
  the Cortex-M1, 32 KiB on the GoRV32) holds no frame of 240 × 240 at
  8 bpp, and on the Cortex-M1 none at 4 bpp.

clut-dma may leave out what minimal-ui does not need, where it saves
resources or clock.

## The bytes

The same bytes as the software engine, `expand_index()`:

- At 4 bpp two pixels a byte, the first pixel in the high nibble.
- At 8 bpp a byte a pixel.
- The CLUT a halfword a colour, little endian; at RGB444 the low 12 bits.
- On the wire, RGB444: two pixels in three bytes, R0G0 B0R1 G1B1.
- On the wire, RGB565: two bytes a pixel, the high byte first.
- A pixel row of the request after the other, `stride` bytes apart in
  memory, into the window set before.

## The proposal

The model in `minimal-display/src/lib.rs`:

```rust
pub struct IndexRequest<'r, const BPP: u32> {
    pub bitmap: &'r [u8], // FB_START: the first pixel, on a whole word
    pub clut: &'r [u16],  // CLUT: a colour an index, read in place
    pub stride: u16,      // LINE_STRIDE: a multiple of 4
    pub width: u16,       // SIZE: even
    pub height: u16,
}
```

and `Bus::start_index()`, the same rules as the 2 bpp `Bus::start()`: the
engine may return before the request is read; until `flush()` returns,
minimal-ui writes nothing of the request's bitmap and CLUT; a command comes
only after `flush()`.

In the registers of clut_dma, as at 2 bpp: FB_START, LINE_STRIDE, SIZE and
the CLUT's address; MAP_START and MAP_NIBBLE not used (as with NO_MAP). The
depth, proposed: BPP2, CTRL bit 6, widened to a field DEPTH, bits 7:6, 0
1 bpp, 1 2 bpp (BPP2 as now), 2 4 bpp, 3 8 bpp; every value written now
keeps its meaning; VERT, bit 4, with 1 bpp only, as now. The CLUT's address
at 4 and 8 bpp: its base ORed with the index without bit 0, shifted to bits
2 and up, no adder; the CLUT aligned to its size rounded up to a power of
two, at least 64 bytes (the cluts of 2 bpp at 128 bytes); minimal-ui places
every CLUT so (`place!`).

## The test vectors

`minimal-ui-demo/examples/rtl_requests.rs` writes the requests of the demo
menu in the format of clut-dma's testbench (`tb/tb_clut_dma.v`): `mem.hex`,
`tests.txt` and `expected.txt`, the expected bytes from `expand_index()`. At
2 bpp the format's bits are FORMAT (1:0), VERT (2), NO_MAP (3), BPP2 (4).
Proposed for 4 and 8 bpp: the depth in bits 5:4, BPP2 widened, as DEPTH
in CTRL: 4 bpp `0x20`, 8 bpp `0x30`, with NO_MAP; the column bits above 1
are CTRL's bits above 3 shifted down by two, as the testbench maps them.
The values in the files: `0x10`, `0x11` at 2 bpp; `0x28`, `0x29` at 4 bpp;
`0x38`, `0x39` at 8 bpp. The column `tile_cols` the strip's width in
tiles, as now. If clut-dma chooses other values, the files are
converted.

The vectors are the realistic traffic: the menu's strips. The worst cases
(a colour change every pixel, narrow requests, every index) come better
from clut-dma's own `tb/ref.c`.

## The figures

- The software expansion on the STM32G0 at 64 MHz, opt-level "z": 28
  cycles a pixel at 8 bpp, 24 at 4 bpp; at opt-level 3, 13 and 15
  (CLUT-ENGINE-PLAN.md, "The software expansion measured"). In software the
  CPU belongs to the display for the whole update.
- The Tang Nano 20K, Cortex-M1 at 54 MHz, SPI 27 MHz, the demo at 2 bpp, a
  whole screen: in software 71.4 ms, by clut_dma 28.3 ms (OVERVIEW.md, at
  minimal-ui `4ae51e1`).
- On the wire, the Tang Nano at 2 bpp by clut_dma (`~/src/clut-dma/sigrok`):
  SCK 26.98 MHz; a request of 2,880 bytes as long as its bits alone, no gap
  between its bytes.
- The bus budget of an 8 bpp mode, a CLUT word held while the colour
  repeats: CLUT-ENGINE-PLAN.md, "The bus budget of the 8 bpp mode".

## The checks

The RTL, the software engine on the Tang Nano and the model on the PC give
the same pixel bytes:

- The RTL against the vectors, in clut-dma's testbench.
- The Tang Nano at `bpp4` and `bpp8` in software, captured with
  `~/src/clut-dma/sigrok`: the reference on the wire. With clut_dma the
  same keys give the same bytes.
- The PC: the bytes the model of the controller receives, in the lines of
  `sigrok/decode.sh`; a capture and a dump compared by `diff`.
