//! minimal-draw: drawing into a frame buffer of CLUT indices, 2, 4 or 8 bits
//! a pixel, integer only. The plan: CLUT-ENGINE-PLAN.md, "The port of
//! minimal-ui to 4 and 8 bpp".
//!
//! - [`ink`]: the pixel writes, at 4 and 8 bpp, by an [`ink::Ink`], a CLUT
//!   index, anti-aliased or solid: a pixel row at a time, or into an
//!   [`ink::Frame`], a whole screen or a strip of it: pixels, runs of a row
//!   and of a column.
//! - [`rbox`]: the rounded box, filled or a frame, a button, a bar, a panel.
//! - [`line`]: the thick line, its ends square, at any angle.
//! - [`font`], [`text`]: the fonts of minimal-ui-fonts, 2 bits a pixel, and
//!   text in an ink.
//! - [`cordic`]: cosine and sine, angle and length, for an MCU without a
//!   CORDIC in hardware; the drawing does not use it, an application may.
#![no_std]

pub mod arc;
pub mod cordic;
pub mod font;
pub mod ink;
pub mod line;
mod math;
pub mod rbox;
pub mod slab;
pub mod text;
