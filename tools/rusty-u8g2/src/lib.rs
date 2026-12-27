// SPDX-License-Identifier: BSD-2-Clause
// Copyright (c) 2026 Koen De Vleeschauwer

//! rusty-u8g2: a faithful port of the drawing of u8g2 (`u8g2`, 1 bit per
//! pixel) and of the anti-aliased line and circle of mui_2bpp (`mui_2bpp`,
//! 2 bits per pixel), the reference of the drawings of minimal-ui. The
//! port reproduces the C exactly, its quirks included (README.md). `case`:
//! the cases the tests compare with the frames of the C (ref/).

#![forbid(unsafe_code)]
// the declarations of the C are kept: the variables first, assigned later
#![allow(clippy::needless_late_init, clippy::assign_op_pattern)]

pub mod case;
pub mod mui_2bpp;
pub mod u8g2;
