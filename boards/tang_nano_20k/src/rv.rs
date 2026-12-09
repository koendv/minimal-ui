// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The Gowin GoRV32 of clut-dma's RISC-V build (fpga/tang_nano_20k_riscv),
//! 24 MHz: the registers of clut_fabric_ahb (fw/hw.h), UART1, the cycle
//! counter, the stack. One On-Chip RAM of 32 KiB for the code, the data,
//! the stack and the display memory: clut_dma reads it over its AHB master.

use core::ptr::{read_volatile, write_volatile};

pub const HZ: u32 = 24_000_000;
pub const NAME: &str = "GoRV32, 24 MHz";

pub fn rd(a: usize) -> u32 {
    unsafe { read_volatile(a as *const u32) }
}

pub fn wr(a: usize, v: u32) {
    unsafe { write_volatile(a as *mut u32, v) }
}

// clut_dma, rtl/clut_dma.v, on the AHB slave port: words only (a byte or
// halfword access is an AHB ERROR)
pub const DMA_CTRL: usize = 0xE800_0000;
pub const DMA_STATUS: usize = 0xE800_0004;
pub const DMA_FB_START: usize = 0xE800_0008;
pub const DMA_MAP_START: usize = 0xE800_000C;
pub const DMA_CLUT: usize = 0xE800_0010;
pub const DMA_LINE_STRIDE: usize = 0xE800_0014;
pub const DMA_MAP_NIBBLE: usize = 0xE800_0018;
pub const DMA_SIZE: usize = 0xE800_001C;

// spi_lcd, fpga/rtl/spi_lcd.v, on APB
pub const SPI_DATA: usize = 0xF800_0040;
pub const SPI_CTRL: usize = 0xF800_0044;
pub const SPI_STATUS: usize = 0xF800_0048;
pub const SPI_DIV: usize = 0xF800_004C;

/// the memory clut_dma reads: the On-Chip RAM
pub const ENGINE_MEMORY: core::ops::Range<usize> = 0x4000_0000..0x4000_8000;

// UART1: 16550 registers at a stride of 4 from 0x20, to the BL616 USB
// serial (/dev/ttyUSB1)
const UART1_RBR: usize = 0xF020_0020; // read: received byte; write: THR; DLAB: DLL
const UART1_DLM: usize = 0xF020_0024;
const UART1_FCR: usize = 0xF020_0028;
const UART1_LCR: usize = 0xF020_002C;
const UART1_LSR: usize = 0xF020_0034; // bit 0 data ready, bit 5 THR empty

pub fn uart_init() {
    let div = (HZ + 8 * 115_200) / (16 * 115_200);
    wr(UART1_LCR, 0x83); // DLAB, 8 bits, no parity, 1 stop bit
    wr(UART1_RBR, div & 0xFF);
    wr(UART1_DLM, div >> 8);
    wr(UART1_LCR, 0x03);
    wr(UART1_FCR, 0x07); // FIFOs on and cleared
}

pub fn uart_write(b: u8) {
    while rd(UART1_LSR) & 0x20 == 0 {}
    wr(UART1_RBR, b as u32);
}

pub fn uart_read() -> Option<u8> {
    if rd(UART1_LSR) & 1 != 0 { Some(rd(UART1_RBR) as u8) } else { None }
}

/// the cycle counter mcycle needs no setting up
pub fn timer_init() {}

/// Core clock cycles, 32 bits, wrapping (mcycle).
pub fn cycles() -> u32 {
    riscv::register::mcycle::read() as u32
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
    let sp: usize;
    unsafe { core::arch::asm!("mv {}, sp", out(reg) sp) };
    sp
}
