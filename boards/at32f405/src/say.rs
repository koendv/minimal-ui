// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! say!: a line on the console without core::fmt: strings and numbers,
//! each by its own write (minimal_ui::number() for the numbers). print!
//! and println! with arguments only in the measuring builds (stream,
//! bench).

use core::fmt::Write as _;

macro_rules! say {
    ($($x:expr),* $(,)?) => {{ $( $crate::say::Say::say($x); )* }};
}

pub trait Say {
    fn say(self);
}

impl Say for &str {
    fn say(self) {
        let _ = crate::Console.write_str(self);
    }
}

impl Say for u32 {
    fn say(self) {
        let _ = crate::Console.write_str(minimal_ui::number(self, minimal_ui::Base::Dec, 1, &mut [0; 10]));
    }
}

impl Say for u16 {
    fn say(self) {
        (self as u32).say();
    }
}

impl Say for u8 {
    fn say(self) {
        (self as u32).say();
    }
}

impl Say for usize {
    fn say(self) {
        (self as u32).say();
    }
}
