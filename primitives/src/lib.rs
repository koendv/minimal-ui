//! Graphics primitives in integer math, anti-aliased, into a frame buffer
//! of a byte a pixel: the colour pair in the high nibble, the level in the
//! low. A pixel written keeps the higher level ([`pixel::put`]); the CLUT
//! makes the colour of each pair and level.
//!
//! - [`ring`]: the thick circle after Vadillo, 15 levels, or 3 with the
//!   feature `levels3`.
//! - [`wu_ring`]: the thick circle as two Wu circles, 3 levels; the thin
//!   circle at width 1, the disc at `w >= 2r`.
//! - [`dial`]: an arc of the thick circle between two radial ends, set by a
//!   finger; only the boxes that change redrawn.
//! - [`line`]: the thick line, flat ends, 3 levels: by rows, by columns,
//!   or by Murphy's walk.
//! - [`slab`]: the band around a line, cut straight across: a thick line
//!   or a trace's segment, by rows only, one bound a row.
//! - [`rbox`]: the rounded box, filled: the corners by a table, a row
//!   its runs or one fill.
//! - [`polyline`]: the thick polyline, round joints and ends, by columns:
//!   a graph's trace.
//! - [`trace`]: an oscilloscope's trace by columns, one run a column.
//! - [`celis`]: Celis's thick line (nano9_raster), integer only; the
//!   feature `celis`.
//! - [`bezier`]: an integer quadratic Bézier at i128, i64 and i32.
//! - [`math`]: the integer square root, the sine at 1/4 degree, the atan2.
//!
//! Integer only: no floating point at run time or at build time.
#![no_std]

pub mod bezier;
#[cfg(feature = "celis")]
pub mod celis;
pub mod dial;
pub mod line;
pub mod math;
pub mod pixel;
pub mod polyline;
pub mod rbox;
pub mod ring;
pub mod slab;
pub mod trace;
pub mod wu_ring;
