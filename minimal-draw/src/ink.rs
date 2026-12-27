//! The pixel writes into a frame buffer of CLUT indices, 2, 4 or 8 bits a
//! pixel.
//!
//! The depth `BPP` is a constant at compile time: `put::<4>` or `put::<8>`.
//! A firmware compiles only the depths it uses, and the 8 bpp code carries
//! nothing of the 4 bpp code. Another depth does not compile:
//!
//! ```compile_fail
//! minimal_draw::ink::put::<1>(&mut [0u8; 4], 0, 1);
//! ```
//!
//! At 4 bpp a byte holds two pixels, the left one in the high nibble, as
//! LVGL's I4 and the bitmaps of clut-dma. A row of `w` pixels takes
//! [`row_bytes`] bytes. At 4 bpp an odd width leaves the low nibble of the
//! last byte unused; the writes clip at the end of the slice, so they may
//! write that nibble.
//!
//! At 2 bpp a byte holds four pixels, the first in the high bits, as
//! minimal-ui's 2 bpp bitmap (u8g2_2bpp of mui_2bpp). A pixel stores a code,
//! the index's two low bits inverted, `!i & 3`, and reads back as the
//! index: index 0, the full colour of `Ink::aa(0)`, code 3, the foreground;
//! its 2/3 and 1/3, indices 1 and 2, codes 2 and 1; index 3, code 0, the
//! background. So the same drawing gives the text colour at 2 bpp, its
//! levels in the tile's colours. An index is below 4, the high bits
//! dropped: of the anti-aliased inks only `Ink::aa(0)`.
//!
//! A [`Frame`] holds a whole picture, or a strip of the screen, of W × H
//! pixels, the size and the depth fixed at compile time; a strip's first
//! row on the screen, `y0`, at run time. Its writes: a pixel
//! ([`Frame::put_level`]), a run of a row ([`Frame::fill`], [`Frame::raise`])
//! and of a column ([`Frame::vfill`], [`Frame::vraise`]).
//!
//! A shape gives each pixel a level of coverage: 0 none, 1 a third, 2 two
//! thirds, 3 full. Level 0 is not drawn. An [`Ink`] is a colour, its CLUT
//! index, and a kind:
//!
//! - [`Ink::aa`], anti-aliased: three consecutive indices, the full colour
//!   first: `base` level 3, `base + 1` level 2, `base + 2` level 1; the
//!   blends towards the element's background, in the CLUT. A pixel already
//!   of the same ink keeps the higher level: in the same ink a lower index
//!   wins. Where a trace's segments overlap at a joint, the edge of one
//!   segment does not cut into the core of the other.
//! - [`Ink::solid`], without anti-aliasing: `base` alone, at levels 2 and 3,
//!   the pixels whose centre lies inside the shape; level 1 not drawn.
//!
//! Between inks the last write wins: an edge over another ink's pixel, or
//! over the background, takes the pixel. The test of the same ink is by
//! index only: a pixel holds no more. The ranges of two anti-aliased inks
//! do not overlap, and no other colour lies in an anti-aliased ink's range:
//! the application's to keep, not checked. An index is below 16 at 4 bpp,
//! an anti-aliased ink's three included; the high bits are dropped.

/// Spans up to this many bytes written by a loop, longer by `fill` (memset).
pub const SHORT_SPAN: usize = 16;

/// A colour to draw with: its CLUT index, the full colour, and whether
/// its edges are anti-aliased.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ink {
    base: u8,
    aa: bool,
}

impl Ink {
    /// Anti-aliased: `base` the full colour, `base + 1` two thirds, `base +
    /// 2` a third.
    pub const fn aa(base: u8) -> Self {
        Ink { base, aa: true }
    }

    /// Without anti-aliasing: `base` at levels 2 and 3.
    pub const fn solid(base: u8) -> Self {
        Ink { base, aa: false }
    }

    /// The index of the full colour.
    pub const fn base(&self) -> u8 {
        self.base
    }

    /// Whether the edges are anti-aliased.
    pub const fn is_aa(&self) -> bool {
        self.aa
    }

    /// The index to write for `level` over a pixel of index `old`, or
    /// `None`: level 0 and above 3 not drawn, nor a solid ink's level 1,
    /// nor a level not above the one an anti-aliased ink's pixel has.
    #[inline(always)]
    pub const fn index(&self, level: u8, old: u8) -> Option<u8> {
        match level {
            3 => Some(self.base),
            1 | 2 if !self.aa => {
                if level == 2 {
                    Some(self.base)
                } else {
                    None
                }
            }
            1 | 2 => {
                let i = self.base.wrapping_add(3 - level);
                // the same ink: a lower index a higher level
                if old.wrapping_sub(self.base) < 3 && i >= old { None } else { Some(i) }
            }
            _ => None,
        }
    }
}

/// The level of a coverage of 0 to 255: `round(3 cov / 255)`, 0 to 3.
#[inline(always)]
pub const fn level(cov: u8) -> u8 {
    ((3 * cov as u32 + 127) / 255) as u8
}

/// The bytes of a row of `w` pixels.
#[inline(always)]
pub const fn row_bytes<const BPP: u32>(w: usize) -> usize {
    const { assert!(BPP == 2 || BPP == 4 || BPP == 8, "BPP is 2, 4 or 8") };
    (w * BPP as usize).div_ceil(8)
}

/// The pixels a row of `len` bytes holds.
#[inline(always)]
pub const fn width<const BPP: u32>(len: usize) -> usize {
    const { assert!(BPP == 2 || BPP == 4 || BPP == 8, "BPP is 2, 4 or 8") };
    len * 8 / BPP as usize
}

/// The index of pixel `x` of `row`.
#[inline(always)]
pub fn get<const BPP: u32>(row: &[u8], x: usize) -> u8 {
    const { assert!(BPP == 2 || BPP == 4 || BPP == 8, "BPP is 2, 4 or 8") };
    of::<BPP>(row[byte::<BPP>(x)], x)
}

/// Pixel `x` of `row` set to index `i`; clipped.
#[inline(always)]
pub fn put<const BPP: u32>(row: &mut [u8], x: i32, i: u8) {
    const { assert!(BPP == 2 || BPP == 4 || BPP == 8, "BPP is 2, 4 or 8") };
    let x = x as u32 as usize;
    if let Some(p) = row.get_mut(byte::<BPP>(x)) {
        set::<BPP>(p, x, i);
    }
}

/// The byte of pixel `x` in its row.
#[inline(always)]
const fn byte<const BPP: u32>(x: usize) -> usize {
    if BPP == 8 {
        x
    } else if BPP == 4 {
        x >> 1
    } else {
        x >> 2
    }
}

/// At 2 bpp the shift of pixel `x` in its byte, the first pixel the high
/// bits.
#[inline(always)]
const fn shift2(x: usize) -> u32 {
    6 - 2 * (x & 3) as u32
}

/// Pixel `x` set to index `i` in `p`, the byte of `x`.
#[inline(always)]
fn set<const BPP: u32>(p: &mut u8, x: usize, i: u8) {
    if BPP == 8 {
        *p = i;
    } else if BPP == 2 {
        // the code, the index's low bits inverted
        let sh = shift2(x);
        *p = (*p & !(3 << sh)) | ((!i & 3) << sh);
    } else if x & 1 == 0 {
        // the constant masks of each half: shorter than a shift by x
        *p = (*p & 0x0F) | (i << 4);
    } else {
        *p = (*p & 0xF0) | (i & 0x0F);
    }
}

/// Pixel `x` of `row` drawn with `ink` at `level` ([`Ink::index`]);
/// clipped.
#[inline(always)]
pub fn put_level<const BPP: u32>(row: &mut [u8], x: i32, level: u8, ink: &Ink) {
    const { assert!(BPP == 2 || BPP == 4 || BPP == 8, "BPP is 2, 4 or 8") };
    let x = x as u32 as usize;
    if let Some(p) = row.get_mut(byte::<BPP>(x)) {
        level_in::<BPP>(p, x, level, ink);
    }
}

/// The index of pixel `x` in `p`, the byte of `x`.
#[inline(always)]
const fn of<const BPP: u32>(p: u8, x: usize) -> u8 {
    if BPP == 8 {
        p
    } else if BPP == 2 {
        !(p >> shift2(x)) & 3
    } else if x & 1 == 0 {
        p >> 4
    } else {
        p & 0x0F
    }
}

/// Pixel `x` in `p`, the byte of `x`, drawn with `ink` at `level`.
#[inline(always)]
fn level_in<const BPP: u32>(p: &mut u8, x: usize, level: u8, ink: &Ink) {
    if let Some(i) = ink.index(level, of::<BPP>(*p, x)) {
        set::<BPP>(p, x, i);
    }
}

/// A frame buffer of `W` × `H` pixels at `BPP` bits, rows of [`Self::STRIDE`]
/// bytes. The size is a constant: the clips compare with immediates, the
/// stride is no load.
///
/// The frame's first row lies at row `y0` of the screen: 0 for a frame of
/// the whole screen ([`Frame::new`]), the strip's first row for a strip
/// ([`Frame::strip`]). The y coordinates of the methods are the screen's:
/// a shape drawn into each strip in turn with the same coordinates. A row
/// lies less than 2^31 from `y0`, as on any screen: the subtraction wraps.
pub struct Frame<'a, const BPP: u32, const W: usize, const H: usize> {
    buf: &'a mut [u8],
    y0: i32,
}

impl<'a, const BPP: u32, const W: usize, const H: usize> Frame<'a, BPP, W, H> {
    /// The bytes of a row.
    pub const STRIDE: usize = row_bytes::<BPP>(W);
    /// The bytes of the frame: the length of a buffer for it.
    pub const LEN: usize = Self::STRIDE * H;

    /// The frame on `buf`, at row 0 of the screen; panics if `buf` is
    /// shorter than [`Self::LEN`].
    pub fn new(buf: &'a mut [u8]) -> Self {
        Self::strip(buf, 0)
    }

    /// The frame on `buf`, its first row at row `y0` of the screen: a strip;
    /// panics if `buf` is shorter than [`Self::LEN`].
    pub fn strip(buf: &'a mut [u8], y0: i32) -> Self {
        assert!(buf.len() >= Self::LEN, "the buffer is shorter than the frame");
        Frame { buf, y0 }
    }

    /// The first row's row on the screen.
    pub fn y0(&self) -> i32 {
        self.y0
    }

    /// Row `y` of the screen, its row in the frame, or `None` outside.
    #[inline(always)]
    fn local(&self, y: i32) -> Option<usize> {
        // a negative row turns large: one compare
        let y = y.wrapping_sub(self.y0);
        if y as u32 >= H as u32 { None } else { Some(y as usize) }
    }

    /// Pixel (x, y) set to index `i`; clipped.
    #[inline(always)]
    pub fn put(&mut self, x: i32, y: i32, i: u8) {
        let Some(y) = self.local(y) else { return };
        if x as u32 >= W as u32 {
            return;
        }
        let x = x as usize;
        if let Some(p) = self.buf.get_mut(y * Self::STRIDE + byte::<BPP>(x)) {
            set::<BPP>(p, x, i);
        }
    }

    /// Pixel (x, y) drawn with `ink` at `level` ([`Ink::index`]); clipped.
    #[inline(always)]
    pub fn put_level(&mut self, x: i32, y: i32, level: u8, ink: &Ink) {
        let Some(y) = self.local(y) else { return };
        if x as u32 >= W as u32 {
            return;
        }
        let x = x as usize;
        if let Some(p) = self.buf.get_mut(y * Self::STRIDE + byte::<BPP>(x)) {
            level_in::<BPP>(p, x, level, ink);
        }
    }

    /// Row `y`, [`Self::STRIDE`] bytes, for the row functions [`put`],
    /// [`put_level`], [`fill`] and [`raise`]; `None` outside the frame. At 4
    /// bpp and an odd `W` the row holds the unused nibble: the row functions
    /// clip at the end of the slice, not at `W`.
    #[inline(always)]
    pub fn row(&mut self, y: i32) -> Option<&mut [u8]> {
        let a = self.local(y)? * Self::STRIDE;
        self.buf.get_mut(a..a + Self::STRIDE)
    }

    /// Pixels (a..=b, y) at level 3 in `ink`; clipped at the frame.
    #[inline(always)]
    pub fn fill(&mut self, y: i32, a: i32, b: i32, ink: &Ink) {
        if let Some(row) = self.row(y) {
            fill::<BPP>(row, a, b.min(W as i32 - 1), ink);
        }
    }

    /// Pixels (a..=b, y) at `level` in `ink` ([`raise`]); clipped at the
    /// frame.
    #[inline(always)]
    pub fn raise(&mut self, y: i32, a: i32, b: i32, level: u8, ink: &Ink) {
        if let Some(row) = self.row(y) {
            raise::<BPP>(row, a, b.min(W as i32 - 1), level, ink);
        }
    }

    /// The bytes of pixels (x, a..=b), a span of a column, clipped: the
    /// first byte, the bytes from it to the last one, `None` if empty.
    #[inline(always)]
    fn column(&mut self, x: i32, a: i32, b: i32) -> Option<&mut [u8]> {
        if x as u32 >= W as u32 || a > b {
            return None;
        }
        let (a, b) = (a.wrapping_sub(self.y0).max(0), b.wrapping_sub(self.y0).min(H as i32 - 1));
        if a > b {
            return None;
        }
        let first = a as usize * Self::STRIDE + byte::<BPP>(x as usize);
        let last = first + (b - a) as usize * Self::STRIDE;
        // one bounds check for the column, none a row
        self.buf.get_mut(first..=last)
    }

    /// Each byte of a column span `s`: `f` on every `STRIDE`-th byte.
    #[inline(always)]
    fn walk(s: &mut [u8], mut f: impl FnMut(&mut u8)) {
        let mut j = 0;
        while j < s.len() {
            f(&mut s[j]);
            j += Self::STRIDE;
        }
    }

    /// Pixels (x, a..=b), a span of a column, at level 3 in `ink`; clipped.
    /// At 4 bpp a loop for each half of the byte: the masks constants.
    #[inline(always)]
    pub fn vfill(&mut self, x: i32, a: i32, b: i32, ink: &Ink) {
        let i = ink.base;
        let Some(s) = self.column(x, a, b) else { return };
        if BPP == 8 {
            Self::walk(s, |p| *p = i);
        } else if BPP == 2 {
            let sh = shift2(x as usize);
            let (keep, code) = (!(3u8 << sh), (!i & 3) << sh);
            Self::walk(s, |p| *p = (*p & keep) | code);
        } else if x & 1 == 0 {
            Self::walk(s, |p| *p = (*p & 0x0F) | (i << 4));
        } else {
            Self::walk(s, |p| *p = (*p & 0xF0) | (i & 0x0F));
        }
    }

    /// Pixels (x, a..=b), a span of a column, at `level` in `ink`, as
    /// [`raise`]; clipped. A column has a pixel a byte: each byte read and
    /// written for its one pixel.
    #[inline(always)]
    pub fn vraise(&mut self, x: i32, a: i32, b: i32, level: u8, ink: &Ink) {
        let Some(d) = plain(level, ink) else {
            if full(level, ink) {
                self.vfill(x, a, b, ink);
            }
            return;
        };
        let (base, i) = (ink.base, ink.base.wrapping_add(d));
        let Some(s) = self.column(x, a, b) else { return };
        if BPP == 8 {
            Self::walk(s, |p| {
                if p.wrapping_sub(base) > d {
                    *p = i;
                }
            });
        } else if BPP == 2 {
            let sh = shift2(x as usize);
            let (base, keep, code) = (base & 3, !(3u8 << sh), (!i & 3) << sh);
            Self::walk(s, |p| {
                if (!(*p >> sh) & 3).wrapping_sub(base) > d {
                    *p = (*p & keep) | code;
                }
            });
        } else {
            let (base, i) = (base & 0x0F, i & 0x0F);
            if x & 1 == 0 {
                Self::walk(s, |p| {
                    if (*p >> 4).wrapping_sub(base) > d {
                        *p = (*p & 0x0F) | (i << 4);
                    }
                });
            } else {
                Self::walk(s, |p| {
                    if (*p & 0x0F).wrapping_sub(base) > d {
                        *p = (*p & 0xF0) | i;
                    }
                });
            }
        }
    }
}

/// Whether `level` in `ink` writes the ink's base over any pixel: level 3,
/// or a solid ink's level 2.
#[inline(always)]
const fn full(level: u8, ink: &Ink) -> bool {
    level == 3 || (level == 2 && !ink.aa)
}

/// For an anti-aliased ink's level 1 or 2: `d`, the index written `base +
/// d`, a pixel kept where its index lies in `base..=base + d`, the same ink
/// at the same or a higher level ([`Ink::index`]); `None` for the other
/// levels and inks.
#[inline(always)]
const fn plain(level: u8, ink: &Ink) -> Option<u8> {
    if ink.aa && (level == 1 || level == 2) { Some(3 - level) } else { None }
}

/// Pixels `a..=b` of `row` at level 3 in `ink`: its base index, the last
/// write winning; clipped. At 8 bpp a memset; at 4 bpp the half bytes at
/// either end, a memset of the index doubled between.
#[inline(always)]
pub fn fill<const BPP: u32>(row: &mut [u8], a: i32, b: i32, ink: &Ink) {
    const { assert!(BPP == 2 || BPP == 4 || BPP == 8, "BPP is 2, 4 or 8") };
    let w = width::<BPP>(row.len()) as i32;
    let (a, b) = (a.max(0), b.min(w - 1));
    if a <= b {
        fill_span::<BPP>(row, a as usize, b as usize, ink);
    }
}

/// [`fill`] of pixels `a..=b`, inside the row and not empty: the
/// primitives' runs, clipped once a scan line.
#[inline(always)]
pub(crate) fn fill_span<const BPP: u32>(row: &mut [u8], mut a: usize, mut b: usize, ink: &Ink) {
    let i = ink.base;
    if BPP == 8 {
        fill_bytes(&mut row[a..=b], i);
        return;
    }
    if BPP == 2 {
        // the pixels of a partial byte at either end, the whole bytes
        // between: the code four times
        while a <= b && a & 3 != 0 {
            set::<2>(&mut row[a >> 2], a, i);
            a += 1;
        }
        while a <= b && b & 3 != 3 {
            set::<2>(&mut row[b >> 2], b, i);
            if b == 0 {
                return;
            }
            b -= 1;
        }
        if a < b {
            fill_bytes(&mut row[a >> 2..=b >> 2], (!i & 3) * 0x55);
        }
        return;
    }
    // a half byte at either end, the whole bytes between
    if a & 1 == 1 {
        let p = &mut row[a >> 1];
        *p = (*p & 0xF0) | (i & 0x0F);
        a += 1;
    }
    if b & 1 == 0 {
        let p = &mut row[b >> 1];
        *p = (*p & 0x0F) | (i << 4);
        if b == 0 {
            return;
        }
        b -= 1;
    }
    if a < b {
        fill_bytes(&mut row[a >> 1..=b >> 1], (i << 4) | (i & 0x0F));
    }
}

/// Pixels `a..=b` of `row` at `level` in `ink`, each by the rule of
/// [`Ink::index`]; clipped. Level 3, and a solid ink's level 2: [`fill`].
/// The index the same for the whole run: per pixel a compare and a write.
/// At 4 bpp the run's two pixels of a byte from one read and one write: a
/// half byte at either end, the whole bytes between.
#[inline(always)]
pub fn raise<const BPP: u32>(row: &mut [u8], a: i32, b: i32, level: u8, ink: &Ink) {
    const { assert!(BPP == 2 || BPP == 4 || BPP == 8, "BPP is 2, 4 or 8") };
    let w = width::<BPP>(row.len()) as i32;
    let (a, b) = (a.max(0), b.min(w - 1));
    if a <= b {
        raise_span::<BPP>(row, a as usize, b as usize, level, ink);
    }
}

/// [`raise`] of pixels `a..=b`, inside the row and not empty.
#[inline(always)]
pub(crate) fn raise_span<const BPP: u32>(row: &mut [u8], mut a: usize, mut b: usize, level: u8, ink: &Ink) {
    let Some(d) = plain(level, ink) else {
        if full(level, ink) {
            fill_span::<BPP>(row, a, b, ink);
        }
        return;
    };
    let (base, i) = (ink.base, ink.base.wrapping_add(d));
    if BPP == 8 {
        for p in &mut row[a..=b] {
            // kept: the same ink at the same or a higher level
            if p.wrapping_sub(base) > d {
                *p = i;
            }
        }
        return;
    }
    if BPP == 2 {
        // a pixel a step: the index read back, compared, the code written
        let base = base & 3;
        while a <= b {
            let p = &mut row[a >> 2];
            if of::<2>(*p, a).wrapping_sub(base) > d {
                set::<2>(p, a, i);
            }
            a += 1;
        }
        return;
    }
    let (base, i) = (base & 0x0F, i & 0x0F);
    if a & 1 == 1 {
        let p = &mut row[a >> 1];
        if (*p & 0x0F).wrapping_sub(base) > d {
            *p = (*p & 0xF0) | i;
        }
        a += 1;
    }
    if b & 1 == 0 {
        let p = &mut row[b >> 1];
        if (*p >> 4).wrapping_sub(base) > d {
            *p = (*p & 0x0F) | (i << 4);
        }
        if b == 0 {
            return;
        }
        b -= 1;
    }
    if a < b {
        for p in &mut row[a >> 1..=b >> 1] {
            let o = *p;
            let (h, l) = (o >> 4, o & 0x0F);
            let h = if h.wrapping_sub(base) > d { i } else { h };
            let l = if l.wrapping_sub(base) > d { i } else { l };
            *p = (h << 4) | l;
        }
    }
}

/// The runs of a scan line into `row`, from the outside in: levels 1 and 2
/// raised, level 3 filled. The intervals `lo[j]..=hi[j]` of level `j + 1`
/// and higher nested, inside the row, the outer one not empty; an empty
/// inner one: the outer one all of the level below.
#[inline(always)]
pub(crate) fn runs<const BPP: u32>(row: &mut [u8], lo: &[i32; 3], hi: &[i32; 3], ink: &Ink) {
    let mut go = |a: i32, b: i32, level: u8| {
        if a <= b {
            if level == 3 {
                fill_span::<BPP>(row, a as usize, b as usize, ink);
            } else {
                raise_span::<BPP>(row, a as usize, b as usize, level, ink);
            }
        }
    };
    let (mut a, mut b) = (lo[0], hi[0]);
    for j in 1..3 {
        if lo[j] > hi[j] {
            go(a, b, j as u8);
            return;
        }
        go(a, lo[j] - 1, j as u8);
        go(hi[j] + 1, b, j as u8);
        (a, b) = (lo[j], hi[j]);
    }
    go(a, b, 3);
}

/// The bytes of `s` set to `v`. Short spans by a loop: a call to memset
/// costs more than the few bytes it writes.
#[inline(always)]
fn fill_bytes(s: &mut [u8], v: u8) {
    if s.len() > SHORT_SPAN {
        s.fill(v);
    } else {
        // LLVM turns a plain loop into a call to memset; the stores through
        // write_volatile keep the loop.
        for p in s {
            // SAFETY: `p` a valid, exclusive reference
            unsafe { core::ptr::write_volatile(p, v) };
        }
    }
}
