// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The display: the panels' offsets and MADCTL, by Panel::new(), against
//! the values of before and those of u8g2; clear() of the whole RAM, on the
//! PC model of the ST7789; no RGB444 to the ILI9341.

use minimal_ui::display::{ILI9341, ST7789, ST7789_ADAFRUIT};
use minimal_ui::sim::{model, NoDelay};
use minimal_ui::{Display, Orientation, Panel, Rgb444, SpiBus};
use Orientation::{Flip, Normal, Rot270, Rot90};

fn xym(p: Panel) -> (u16, u16, u8) {
    (p.x_offset, p.y_offset, p.madctl)
}

/// The six named panels: the values of c2a19c8, before Panel::new().
#[test]
fn named_panels() {
    assert_eq!(xym(Panel::P240X240), (0, 80, 0xC0));
    assert_eq!(xym(Panel::P240X240_FLIP), (0, 0, 0x00));
    assert_eq!(xym(Panel::P240X280), (0, 20, 0xC0));
    assert_eq!(xym(Panel::P240X280_FLIP), (0, 20, 0x00));
    assert_eq!(xym(Panel::P240X320), (0, 0, 0xC0));
    assert_eq!(xym(Panel::P240X320_FLIP), (0, 0, 0x00));
}

/// The ST7789 panels of u8g2's u8x8_d_st7789.c (branch clut, https://github.com/koendv/u8g2/tree/clut):
/// the CASET and RASET offsets, MADCTL 0xC0, 0x00, 0xA0 (MY MV), 0x60 (MX MV).
#[test]
fn st7789_u8g2() {
    let p = |w, h, x, y, o| xym(Panel::new(&ST7789, w, h, x, y, o));
    // 240 x 240: y 80, or 0 flipped; rotated x 80, or 0
    assert_eq!(p(240, 240, 0, 80, Rot90), (80, 0, 0xA0));
    assert_eq!(p(240, 240, 0, 80, Rot270), (0, 0, 0x60));
    // 240 x 280: y 20 both ways; rotated x 20 both ways
    assert_eq!(p(240, 280, 0, 20, Rot90), (20, 0, 0xA0));
    assert_eq!(p(240, 280, 0, 20, Rot270), (20, 0, 0x60));
    // 240 x 320: no offset
    assert_eq!(p(240, 320, 0, 0, Rot90), (0, 0, 0xA0));
    assert_eq!(p(240, 320, 0, 0, Rot270), (0, 0, 0x60));
    // 135 x 240: x 53, or 52 flipped, y 40; rotated x 40, y 52, or 53
    assert_eq!(p(135, 240, 53, 40, Normal), (53, 40, 0xC0));
    assert_eq!(p(135, 240, 53, 40, Flip), (52, 40, 0x00));
    assert_eq!(p(135, 240, 53, 40, Rot90), (40, 52, 0xA0));
    assert_eq!(p(135, 240, 53, 40, Rot270), (40, 53, 0x60));
}

/// The ILI9341: BGR by default, MADCTL 0x48 (MX BGR) and 0xE8 (MX MY MV
/// BGR) as u8g2's u8x8_d_ili9341.c; bgr() sets and clears it.
#[test]
fn ili9341_bgr() {
    let n = Panel::new(&ILI9341, 240, 320, 0, 0, Normal);
    let r = Panel::new(&ILI9341, 240, 320, 0, 0, Rot270);
    assert_eq!(xym(n), (0, 0, 0x48));
    assert_eq!(xym(Panel::new(&ILI9341, 240, 320, 0, 0, Flip)), (0, 0, 0x88));
    assert_eq!(xym(r), (0, 0, 0xE8));
    assert_eq!(n.bgr(false).madctl, 0x40);
    assert_eq!(r.bgr(false).madctl, 0xE0);
    assert_eq!(Panel::P240X280.bgr(true).madctl, 0xC8);
    assert_eq!(Panel::P240X280.bgr(true).bgr(false).madctl, 0xC0);
}

/// clear(): every pixel of the 240 x 320 RAM black, 240 x 320 x 1.5 bytes,
/// in the normal orientation and rotated (MV: 320 columns, 240 rows); with
/// a buffer of 100 bytes, sent 96 at a time.
#[test]
fn clear_st7789() {
    for (o, tx_len) in [(Normal, 360), (Rot90, 100), (Rot270, 360), (Flip, 100)] {
        let (m, spi, dc) = model();
        m.borrow_mut().ram.fill(0xFFF);
        let tx: &'static mut [u8] = Box::leak(vec![0u8; tx_len].into_boxed_slice());
        let mut display = Display::new(SpiBus::new(spi, dc, tx), Panel::new(&ST7789, 240, 280, 0, 20, o), Rgb444);
        display.init(ST7789_ADAFRUIT, &mut NoDelay).unwrap();
        display.clear().unwrap();
        let m = m.borrow();
        assert_eq!(m.bytes, 240 * 320 * 3 / 2, "{o:?}");
        assert!(m.ram.iter().all(|&c| c == 0), "{o:?}: {} pixels not black", m.ram.iter().filter(|&&c| c != 0).count());
    }
}

/// Display::new() in RGB444 on the ILI9341, which takes no RGB444: a panic.
#[test]
#[should_panic(expected = "display: the controller takes no RGB444")]
fn ili9341_no_rgb444() {
    let (_m, spi, dc) = model();
    let tx: &'static mut [u8] = Box::leak(vec![0u8; 360].into_boxed_slice());
    Display::new(SpiBus::new(spi, dc, tx), Panel::new(&ILI9341, 240, 320, 0, 0, Normal), Rgb444);
}
