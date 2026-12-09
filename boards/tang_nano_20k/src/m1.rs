// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The Gowin Cortex-M1 of clut-dma's ARM build (fpga/tang_nano_20k_arm),
//! 54 MHz: the registers of clut_fabric (fw/hw.h), UART0, SysTick, the
//! stack. clut_dma reads fbmem only: the bitmap, the tile map and the cluts
//! are there (memory-m1.x).

use core::ptr::{read_volatile, write_volatile};
use core::sync::atomic::{AtomicU32, Ordering};

pub const HZ: u32 = 54_000_000;
pub const NAME: &str = "Cortex-M1, 54 MHz";

pub fn rd(a: usize) -> u32 {
    unsafe { read_volatile(a as *const u32) }
}

pub fn wr(a: usize, v: u32) {
    unsafe { write_volatile(a as *mut u32, v) }
}

// clut_dma, rtl/clut_dma.v, on APB
pub const DMA_CTRL: usize = 0x6000_0000;
pub const DMA_STATUS: usize = 0x6000_0004;
pub const DMA_FB_START: usize = 0x6000_0008;
pub const DMA_MAP_START: usize = 0x6000_000C;
pub const DMA_CLUT: usize = 0x6000_0010;
pub const DMA_LINE_STRIDE: usize = 0x6000_0014;
pub const DMA_MAP_NIBBLE: usize = 0x6000_0018;
pub const DMA_SIZE: usize = 0x6000_001C;

// spi_lcd, fpga/rtl/spi_lcd.v, on APB
pub const SPI_DATA: usize = 0x6000_0040;
pub const SPI_CTRL: usize = 0x6000_0044;
pub const SPI_STATUS: usize = 0x6000_0048;
pub const SPI_DIV: usize = 0x6000_004C;

/// the memory clut_dma reads: fbmem
pub const ENGINE_MEMORY: core::ops::Range<usize> = 0x8000_0000..0x8000_4000;

// UART0, a CMSDK APB UART, to the BL616 USB serial (/dev/ttyUSB1)
const UART0_DATA: usize = 0x5000_4000;
const UART0_STATE: usize = 0x5000_4004; // bit 0 tx full, bit 1 rx full
const UART0_CTRL: usize = 0x5000_4008; // bit 0 tx, bit 1 rx enable
const UART0_BAUDDIV: usize = 0x5000_4010;

pub fn uart_init() {
    wr(UART0_BAUDDIV, (HZ + 115_200 / 2) / 115_200);
    wr(UART0_CTRL, 3);
}

pub fn uart_write(b: u8) {
    while rd(UART0_STATE) & 1 != 0 {}
    wr(UART0_DATA, b as u32);
}

pub fn uart_read() -> Option<u8> {
    if rd(UART0_STATE) & 2 != 0 { Some(rd(UART0_DATA) as u8) } else { None }
}

/// the overflows of SysTick, 24 bits at 54 MHz: one every 0.31 s
static TICKS_HI: AtomicU32 = AtomicU32::new(0);

#[cortex_m_rt::exception]
fn SysTick() {
    // ARMv6-M has no atomic add; the handler is the only writer
    TICKS_HI.store(TICKS_HI.load(Ordering::Relaxed) + 1, Ordering::Relaxed);
}

const SYST_CSR: usize = 0xE000_E010;
const SYST_RVR: usize = 0xE000_E014;
const SYST_CVR: usize = 0xE000_E018;

pub fn timer_init() {
    wr(SYST_RVR, 0xFF_FFFF);
    wr(SYST_CVR, 0);
    wr(SYST_CSR, 7); // enable, interrupt, the core clock
}

/// Core clock cycles, 32 bits, wrapping.
pub fn cycles() -> u32 {
    loop {
        let hi = TICKS_HI.load(Ordering::Relaxed);
        let lo = 0xFF_FFFF - rd(SYST_CVR);
        if hi == TICKS_HI.load(Ordering::Relaxed) {
            return hi << 24 | lo;
        }
    }
}

unsafe extern "C" {
    static mut __sheap: u32;
    static _stack_start: u32;
}

/// The end of the static RAM, where the stack may grow down to.
pub fn ram_free() -> usize {
    &raw mut __sheap as usize
}

/// The top of the stack.
pub fn stack_top() -> usize {
    &raw const _stack_start as usize
}

pub fn sp() -> usize {
    cortex_m::register::msp::read() as usize
}
