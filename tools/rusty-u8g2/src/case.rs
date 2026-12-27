// SPDX-License-Identifier: BSD-2-Clause
// Copyright (c) 2026 Koen De Vleeschauwer

//! The cases: a fixed list of shapes, each drawn by the C reference
//! (ref/) and by the port, compared frame by frame. This list is the only
//! one: `cargo run -p rusty-u8g2 --bin cases u8g2` writes the list for the
//! C programs, the tests run the list.
//!
//! A case is one line: operations separated by "; ", each a name and its
//! numbers, for example `color 2; box 10 10 30 20; disc 40 32 12 15`. The
//! line is also the description of the case in ref/data. A number below
//! 0 is passed as u8g2_uint_t, wrapped to 16 bits, in C and in Rust.
//!
//! Each case is drawn on a fresh screen (draw colour 1, no clip window),
//! all its operations on every page of the page loop, as in u8g2's
//! picture loop.
//!
//! Left out, as C crashes or hangs on them (README.md, the quirks): an arc
//! of radius 0, an ellipse or filled ellipse of rx = ry = 0, a clip window
//! of width 0 or height 0 that is not empty in the other direction, an
//! inverted clip window.

use crate::mui_2bpp as m;
use crate::u8g2 as u;
use std::fmt;

/// The screen of the cases, in pixels.
pub const WIDTH: usize = 80;
pub const HEIGHT: usize = 64;
/// The page heights of the cases, in tile rows: the whole screen as one
/// page, a tile row a page, and 3 tile rows a page (the last page 2 rows).
pub const PAGE_ROWS: [u8; 3] = [8, 1, 3];
/// The bytes of a frame of u8g2: 1 bit per pixel.
pub const U8G2_FRAME: usize = WIDTH * HEIGHT / 8;
/// The bytes of a frame of mui_2bpp: 2 bits per pixel.
pub const MUI_2BPP_FRAME: usize = WIDTH * HEIGHT / 4;

/// An operation: the name and the numbers.
#[derive(Clone, Debug)]
pub struct Op {
    pub name: &'static str,
    pub args: Vec<i32>,
}

/// A case: its operations.
#[derive(Clone, Debug)]
pub struct Case {
    pub ops: Vec<Op>,
}

impl fmt::Display for Case {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for (i, op) in self.ops.iter().enumerate() {
            if i > 0 {
                write!(f, "; ")?;
            }
            write!(f, "{}", op.name)?;
            for a in &op.args {
                write!(f, " {a}")?;
            }
        }
        Ok(())
    }
}

/// The list of cases, as it is built.
struct List(Vec<Case>);

impl List {
    /// a case of one operation
    fn one(&mut self, name: &'static str, args: &[i32]) {
        self.0.push(Case { ops: vec![Op { name, args: args.to_vec() }] });
    }
    /// a case of several operations
    fn ops(&mut self, ops: &[(&'static str, &[i32])]) {
        self.0.push(Case { ops: ops.iter().map(|(name, args)| Op { name, args: args.to_vec() }).collect() });
    }
}

/// Radii of the masks
const MASK_RADII: [i32; 8] = [0, 1, 2, 3, 4, 7, 12, 25];
/// Centres near and past the edges
const EDGES: [(i32, i32); 13] =
    [(0, 0), (79, 0), (0, 63), (79, 63), (40, 0), (40, 63), (0, 32), (79, 32), (-5, 32), (85, 32), (40, -5), (40, 70), (-20, -20)];

/// The lines, of both modules: every octant, both directions, the axes,
/// the diagonals, lengths 0 and 1, end points outside the screen.
fn lines(l: &mut List) {
    // a star from the centre to the points of a square ring, and back
    let (cx, cy, r) = (40, 32, 24);
    let mut ring = Vec::new();
    for t in (-r..r).step_by(4) {
        ring.push((cx + t, cy - r)); // top, left to right
        ring.push((cx + r, cy + t)); // right, top to bottom
        ring.push((cx - t, cy + r)); // bottom, right to left
        ring.push((cx - r, cy - t)); // left, bottom to top
    }
    for &(x, y) in &ring {
        l.one("line", &[cx, cy, x, y]);
        l.one("line", &[x, y, cx, cy]);
    }
    // horizontal, vertical, 45 degrees, both directions
    for [x1, y1, x2, y2] in [[10, 20, 60, 20], [20, 5, 20, 55], [10, 10, 50, 50], [50, 10, 10, 50]] {
        l.one("line", &[x1, y1, x2, y2]);
        l.one("line", &[x2, y2, x1, y1]);
    }
    // length 0 and 1
    for [x2, y2] in [[30, 30], [31, 30], [30, 31], [31, 31], [29, 29], [32, 31]] {
        l.one("line", &[30, 30, x2, y2]);
    }
    // end points outside the screen, below 0 included
    for a in [
        [-5, 10, 20, 30],
        [20, 30, -5, 10],
        [10, -5, 30, 20],
        [-10, -10, 90, 70],
        [70, 10, 100, 40],
        [0, 0, 79, 63],
        [79, 0, 0, 63],
        [0, 63, 79, 0],
        [40, -20, 40, 80],
        [-20, 32, 100, 32],
        [90, -3, -3, 70],
        [100, 100, 120, 120],
        [-30, -30, -5, -5],
        [-1, 5, 10, 5],
        [10, 5, -1, 5],
        [5, -1, 5, 10],
    ] {
        l.one("line", &a);
    }
}

/// Circles and discs of both modules: radius 0 to 30, the 15 masks,
/// centres near and past the edges.
fn circles(l: &mut List) {
    for name in ["circle", "disc"] {
        for r in 0..=30 {
            l.one(name, &[40, 32, r, 15]);
        }
        for mask in 1..=15 {
            for r in MASK_RADII {
                l.one(name, &[40, 32, r, mask]);
            }
        }
        for (x, y) in EDGES {
            for r in [3, 10, 25] {
                l.one(name, &[x, y, r, 15]);
            }
        }
    }
}

/// The cases of u8g2.
pub fn u8g2_cases() -> Vec<Case> {
    let mut l = List(Vec::new());

    lines(&mut l);
    circles(&mut l);

    // ellipses and filled ellipses: a grid of radii (not rx = ry = 0, C
    // hangs or overruns the buffer), the masks, the edges
    const RADII: [i32; 10] = [0, 1, 2, 3, 4, 5, 7, 10, 14, 20];
    for name in ["ellipse", "fellipse"] {
        for rx in RADII {
            for ry in RADII {
                if rx != 0 || ry != 0 {
                    l.one(name, &[40, 32, rx, ry, 15]);
                }
            }
        }
        for mask in 1..=15 {
            for (rx, ry) in [(10, 5), (3, 12), (20, 20)] {
                l.one(name, &[40, 32, rx, ry, mask]);
            }
        }
        for (x, y) in [(0, 0), (79, 63), (-3, 32), (40, 66)] {
            l.one(name, &[x, y, 12, 7, 15]);
        }
    }

    // boxes and frames: w and h of 0, 1, 2 and larger; partly outside
    const SIZES: [i32; 6] = [0, 1, 2, 3, 8, 30];
    for name in ["box", "frame"] {
        for w in SIZES {
            for h in SIZES {
                l.one(name, &[10, 10, w, h]);
            }
        }
        for a in [
            [-5, -5, 20, 20],
            [70, 50, 20, 20],
            [-5, 30, 20, 10],
            [30, -5, 10, 20],
            [60, 40, 30, 30],
            [-100, -100, 20, 20],
            [-10, -10, 100, 90],
        ] {
            l.one(name, &a);
        }
    }

    // rounded boxes and frames: radii from 0 to more than half of w or h
    for name in ["rbox", "rframe"] {
        for (w, h) in [(1, 1), (2, 2), (3, 3), (5, 5), (10, 10), (21, 21), (30, 11), (11, 30)] {
            for r in [0, 1, 2, 3, 5, 8, 11, 16] {
                l.one(name, &[20, 10, w, h, r]);
            }
        }
        l.one(name, &[-5, -5, 30, 20, 5]);
        l.one(name, &[60, 50, 30, 20, 5]);
    }

    // arcs: start and end across the 256 steps (start > end included),
    // start = end: a full circle (radius 0 left out: C divides by 0)
    const ANGLES: [i32; 16] = [0, 1, 16, 31, 32, 33, 63, 64, 65, 100, 127, 128, 160, 191, 192, 255];
    for start in ANGLES {
        for end in ANGLES {
            l.one("arc", &[40, 32, 25, start, end]);
        }
    }
    for r in 1..=30 {
        l.one("arc", &[40, 32, r, 0, 0]);
    }
    for a in [[0, 0, 20, 0, 64], [79, 63, 20, 128, 200], [-5, 32, 15, 10, 240]] {
        l.one("arc", &a);
    }

    // the pixel and the lines of u8g2_hvline.c, dir 2 and 3 included
    for a in [[0, 0], [79, 63], [80, 0], [0, 64], [-1, 5]] {
        l.one("pixel", &a);
    }
    for a in [
        [-5, 10, 20, 0],
        [70, 12, 20, 0],
        [10, 14, 0, 0],
        [5, -5, 20, 1],
        [7, 60, 20, 1],
        [30, 20, 10, 2],
        [30, 20, 10, 3],
        [5, 30, 10, 2],
        [30, 5, 10, 3],
    ] {
        l.one("hvline", &a);
    }

    // draw colours: 0 on a filled background, 1 and 2 with overlapping
    // shapes; 3 is taken as 1
    let shapes: [(&'static str, &[i32]); 10] = [
        ("disc", &[40, 32, 20, 15]),
        ("circle", &[40, 32, 20, 15]),
        ("line", &[0, 0, 79, 63]),
        ("box", &[20, 20, 30, 20]),
        ("frame", &[10, 10, 60, 44]),
        ("rbox", &[10, 10, 60, 44, 8]),
        ("rframe", &[10, 10, 60, 44, 8]),
        ("ellipse", &[40, 32, 30, 20, 15]),
        ("fellipse", &[40, 32, 30, 20, 15]),
        ("arc", &[40, 32, 25, 0, 128]),
    ];
    // the draw colour stays set from one page to the next: a case that
    // changes the colour sets colour 1 first, as a program has to
    for s in shapes {
        l.ops(&[("color", &[1]), ("box", &[0, 0, 80, 64]), ("color", &[0]), s]);
    }
    for s in shapes {
        l.ops(&[("color", &[2]), s]);
    }
    for c in [1, 2] {
        l.ops(&[("color", &[c]), ("disc", &[30, 32, 20, 15]), ("disc", &[50, 32, 20, 15])]);
        l.ops(&[("color", &[c]), ("box", &[10, 10, 40, 30]), ("box", &[30, 20, 40, 30])]);
    }
    l.ops(&[("color", &[2]), ("box", &[0, 0, 80, 64]), ("circle", &[40, 32, 25, 15])]);
    for mask in [3, 5, 6, 9, 10, 12] {
        l.ops(&[("color", &[2]), ("disc", &[40, 32, 15, mask])]);
    }
    l.ops(&[("color", &[3]), ("disc", &[40, 32, 15, 15])]);
    l.ops(&[("color", &[2]), ("disc", &[40, 32, 15, 15]), ("color", &[0]), ("box", &[30, 0, 20, 64])]);
    // without colour 1 first: from the second page on, the box is drawn
    // in colour 0
    l.ops(&[("box", &[0, 0, 80, 64]), ("color", &[0]), ("disc", &[40, 32, 20, 15])]);

    // clip windows: partial, empty, outside the screen, larger than the
    // screen; one window set, then a second
    let clipped: [(&'static str, &[i32]); 11] = [
        ("disc", &[40, 32, 30, 15]),
        ("circle", &[40, 32, 30, 15]),
        ("line", &[0, 0, 79, 63]),
        ("line", &[79, 0, 0, 63]),
        ("box", &[0, 0, 80, 64]),
        ("frame", &[10, 5, 60, 54]),
        ("rbox", &[5, 5, 70, 54, 10]),
        ("rframe", &[5, 5, 70, 54, 10]),
        ("ellipse", &[40, 32, 35, 25, 15]),
        ("fellipse", &[40, 32, 35, 25, 15]),
        ("arc", &[40, 32, 28, 0, 200]),
    ];
    for s in clipped {
        l.ops(&[("clip", &[20, 10, 60, 50]), s]);
    }
    for s in [("fellipse", &[40, 32, 35, 25, 15][..]), ("box", &[0, 0, 80, 64])] {
        l.ops(&[("clip", &[13, 11, 67, 45]), s]);
    }
    for w in [[30, 30, 30, 30], [90, 70, 120, 100], [-20, -20, -5, -5], [0, 0, 1000, 1000], [0, 0, 80, 64]] {
        for s in [("box", &[0, 0, 80, 64][..]), ("disc", &[40, 32, 20, 15]), ("line", &[0, 0, 79, 63])] {
            l.ops(&[("clip", &w), s]);
        }
    }
    l.ops(&[("clip", &[0, 0, 40, 64]), ("clip", &[30, 20, 80, 64]), ("box", &[0, 0, 80, 64])]);
    l.ops(&[("clip", &[10, 10, 30, 30]), ("disc", &[40, 32, 30, 15]), ("clip", &[50, 30, 70, 60]), ("disc", &[40, 32, 30, 15])]);
    l.ops(&[("clip", &[10, 10, 30, 30]), ("maxclip", &[]), ("box", &[0, 0, 80, 64])]);
    l.ops(&[("clip", &[20, 10, 60, 50]), ("color", &[2]), ("box", &[0, 0, 80, 64]), ("disc", &[40, 32, 15, 15])]);

    l.0
}

/// The cases of mui_2bpp: the lines, the circles and discs of u8g2's
/// list; the box and the pixel of a level, the helpers they call.
pub fn mui_2bpp_cases() -> Vec<Case> {
    let mut l = List(Vec::new());

    lines(&mut l);
    circles(&mut l);

    // boxes: w and h of 0, 1, 2 and larger; partly outside; every start
    // and end within a byte of 4 pixels
    for w in [0, 1, 2, 3, 8, 30] {
        for h in [0, 1, 2, 3, 8, 30] {
            l.one("box", &[10, 10, w, h]);
        }
    }
    for a in [
        [-5, -5, 20, 20],
        [70, 50, 20, 20],
        [-5, 30, 20, 10],
        [30, -5, 10, 20],
        [60, 40, 30, 30],
        [-100, -100, 20, 20],
        [-10, -10, 100, 90],
    ] {
        l.one("box", &a);
    }
    for x in 0..8 {
        for w in [1, 2, 3, 4, 5, 9] {
            l.one("box", &[x, 5, w, 3]);
        }
    }

    // the pixel of a level: 0 to 3, 4 taken as 3, the larger level kept
    for level in 0..=4 {
        l.one("level", &[10 + level, 10, level]);
    }
    l.ops(&[("level", &[20, 20, 2]), ("level", &[20, 20, 1])]);
    l.ops(&[("level", &[20, 20, 1]), ("level", &[20, 20, 3])]);
    for a in [[-1, 5, 3], [80, 5, 3], [5, -1, 3], [5, 64, 3], [79, 63, 3]] {
        l.one("level", &a);
    }
    l.ops(&[("disc", &[40, 32, 20, 15]), ("circle", &[40, 32, 25, 15]), ("line", &[0, 0, 79, 63])]);

    l.0
}

/// A number of a case as u8g2_uint_t: wrapped to 16 bits.
fn uint(v: i32) -> u16 {
    v as u16
}

/// One operation of u8g2.
fn u8g2_op(g: &mut u::U8g2, op: &Op) {
    let a: Vec<u16> = op.args.iter().map(|&v| uint(v)).collect();
    match op.name {
        "color" => u::u8g2_set_draw_color(g, a[0] as u8),
        "clip" => u::u8g2_set_clip_window(g, a[0], a[1], a[2], a[3]),
        "maxclip" => u::u8g2_set_max_clip_window(g),
        "pixel" => u::u8g2_draw_pixel(g, a[0], a[1]),
        "hvline" => u::u8g2_draw_hv_line(g, a[0], a[1], a[2], a[3] as u8),
        "line" => u::u8g2_draw_line(g, a[0], a[1], a[2], a[3]),
        "circle" => u::u8g2_draw_circle(g, a[0], a[1], a[2], a[3] as u8),
        "disc" => u::u8g2_draw_disc(g, a[0], a[1], a[2], a[3] as u8),
        "ellipse" => u::u8g2_draw_ellipse(g, a[0], a[1], a[2], a[3], a[4] as u8),
        "fellipse" => u::u8g2_draw_filled_ellipse(g, a[0], a[1], a[2], a[3], a[4] as u8),
        "box" => u::u8g2_draw_box(g, a[0], a[1], a[2], a[3]),
        "frame" => u::u8g2_draw_frame(g, a[0], a[1], a[2], a[3]),
        "rbox" => u::u8g2_draw_rbox(g, a[0], a[1], a[2], a[3], a[4]),
        "rframe" => u::u8g2_draw_rframe(g, a[0], a[1], a[2], a[3], a[4]),
        "arc" => u::u8g2_draw_arc(g, a[0], a[1], a[2], a[3] as u8, a[4] as u8),
        name => panic!("u8g2: no operation {name}"),
    }
}

/// The frame of a case drawn by the port of u8g2, with pages of page_rows
/// tile rows: as ref/u8g2_ref.c.
pub fn draw_u8g2(case: &Case, page_rows: u8) -> Vec<u8> {
    let info = u::DisplayInfo {
        tile_width: (WIDTH / 8) as u8,
        tile_height: (HEIGHT / 8) as u8,
        pixel_width: WIDTH as u16,
        pixel_height: HEIGHT as u16,
    };
    let mut frame = vec![0u8; U8G2_FRAME];
    let mut buf = vec![0u8; WIDTH * 8 * page_rows as usize];
    let mut g = u::u8g2_setup_buffer(info, &mut frame, &mut buf, page_rows);
    u::u8g2_first_page(&mut g);
    loop {
        for op in &case.ops {
            u8g2_op(&mut g, op);
        }
        if u::u8g2_next_page(&mut g) == 0 {
            break;
        }
    }
    frame
}

/// One operation of mui_2bpp.
fn mui_2bpp_op<const P: usize>(g: &mut m::U8g2<WIDTH, HEIGHT, P>, op: &Op) {
    let a: Vec<u16> = op.args.iter().map(|&v| uint(v)).collect();
    match op.name {
        "level" => m::u8g2_draw_pixel_level(g, a[0], a[1], a[2] as u8),
        "line" => m::u8g2_draw_line(g, a[0], a[1], a[2], a[3]),
        "circle" => m::u8g2_draw_circle(g, a[0], a[1], a[2], a[3] as u8),
        "disc" => m::u8g2_draw_disc(g, a[0], a[1], a[2], a[3] as u8),
        "box" => m::u8g2_draw_box(g, a[0], a[1], a[2], a[3]),
        name => panic!("mui_2bpp: no operation {name}"),
    }
}

fn draw_mui_2bpp_pages<const P: usize>(case: &Case) -> Vec<u8> {
    let mut frame = vec![0u8; MUI_2BPP_FRAME];
    let mut buf = vec![0u8; m::U8g2::<WIDTH, HEIGHT, P>::U8G2_BUF_SIZE];
    let mut g: m::U8g2<WIDTH, HEIGHT, P> = m::u8g2_setup_display_2bpp(&mut buf, &mut frame);
    m::u8g2_first_page(&mut g);
    loop {
        for op in &case.ops {
            mui_2bpp_op(&mut g, op);
        }
        if m::u8g2_next_page(&mut g) == 0 {
            break;
        }
    }
    frame
}

/// The frame of a case drawn by the port of mui_2bpp, with pages of
/// page_rows tile rows (one of PAGE_ROWS): as ref/mui_2bpp_ref.c, built
/// with U8G2_PAGE_ROWS = page_rows.
pub fn draw_mui_2bpp(case: &Case, page_rows: u8) -> Vec<u8> {
    match page_rows {
        8 => draw_mui_2bpp_pages::<8>(case),
        1 => draw_mui_2bpp_pages::<1>(case),
        3 => draw_mui_2bpp_pages::<3>(case),
        n => panic!("mui_2bpp: no build with {n} page rows"),
    }
}
