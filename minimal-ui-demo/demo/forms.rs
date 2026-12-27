// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

// The demo menu, after mui_2bpp's (demo/menu.c, forms_en.c, forms_zh.c), as
// forms of minimal-ui: its state, the two user interfaces UI_EN and UI_ZH,
// the status row, its screen; in the layout of SKILL.md and STYLE.md.
// Against mui_2bpp's: Brightness on SETTINGS beside Backlight, VALUES the
// serial port's form, SERIAL / 串口; ABOUT only the display memory, and
// Back. Included by the tests, the examples and the boards, after `mod
// fonts` with NOTO_SC_24 and ICONS_24, and `const DEMO_HEIGHT: u16`, the
// screen's height, 240 or 280.

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Main,
    Settings,
    Serial,
    About,
}
#[derive(Clone, Copy)]
enum Flag {
    Backlight,
    Sleep,
}
#[derive(Clone, Copy)]
enum Num {
    Brightness,
}
#[derive(Clone, Copy)]
enum Sel {
    Language,
    Speed,
    StopBits,
}
#[derive(Clone, Copy, PartialEq)]
enum Txt {
    Vram,
}
#[derive(Clone, Copy, PartialEq)]
enum No {}
#[derive(Clone, Copy)]
enum Level {
    Signal,
    Wifi,
    Warning,
    Bluetooth,
    Battery,
}

/// the state of the demo, as menu.c
struct Demo {
    language: u8,
    backlight: bool,
    sleep: bool,
    brightness: i16,
    speed: u8,
    stop_bits: u8,
    /// battery, signal, wifi, bluetooth, warning
    status: [u8; 5],
    /// the display memory in bytes, for the about form: the board's own
    vram: u32,
}

/// the display memory of the demo of mui_2bpp on clut-dma (bitmap 14,400,
/// tile map 450, clut 128): the about form on the PC, as the reference
const MUI_2BPP_VRAM: u32 = 14400 + 450 + 128;

impl App for Demo {
    type Page = Page;
    type Flag = Flag;
    type Num = Num;
    type Sel = Sel;
    type Txt = Txt;
    type Level = Level;
    type List = No;
    type Exit = No;
    type Picture = No;
    type Theme = minimal_ui::DefaultTheme;
    // no edit mode: select steps a value, up and down step it; a touch panel
    // as five keys (tap, drags up, down, left, right), mui_2bpp's UpDown
    // tested by mui_test
    const EDIT: Edit = Edit::Select;

    fn flag(&mut self, id: Flag) -> &mut bool {
        match id {
            Flag::Backlight => &mut self.backlight,
            Flag::Sleep => &mut self.sleep,
        }
    }
    fn num(&mut self, id: Num) -> &mut i16 {
        match id {
            Num::Brightness => &mut self.brightness,
        }
    }
    fn sel(&mut self, id: Sel) -> &mut u8 {
        match id {
            Sel::Language => &mut self.language,
            Sel::Speed => &mut self.speed,
            Sel::StopBits => &mut self.stop_bits,
        }
    }
    /// the about form: only the display memory, the board's own (on the PC
    /// that of the demo of mui_2bpp, MUI_2BPP_VRAM)
    fn text(&mut self, id: Txt, out: &mut dyn core::fmt::Write) {
        match id {
            Txt::Vram => {
                // tenths of a KB, rounded: 1215 bytes 1.2 KB
                let t = (self.vram * 10 + 512) >> 10;
                // without core::fmt: number(), as the crate
                let mut d = [0; 10];
                let _ = out.write_str(minimal_ui::number(t / 10, minimal_ui::Base::Dec, 1, &mut d));
                let _ = out.write_str(".");
                let _ = out.write_str(minimal_ui::number(t % 10, minimal_ui::Base::Dec, 1, &mut d));
                let _ = out.write_str(" KB");
            }
        }
    }
    fn level(&mut self, id: Level) -> u8 {
        let [battery, signal, wifi, bluetooth, warning] = self.status;
        match id {
            Level::Battery => battery % 9,
            Level::Signal => signal % 4,
            Level::Wifi => wifi % 5,
            Level::Bluetooth => bluetooth % 2,
            Level::Warning => warning % 2,
        }
    }
}

const TEXT: Font = Font(&fonts::NOTO_SC_24);
const ICONS: Font = Font(&fonts::ICONS_24);

/// the screen: 240 wide, DEMO_HEIGHT high (the includer's); the status row
/// and the back zone 24 pixels, the title 32, the content rows between
static SCREEN: minimal_ui::Screen = minimal_ui::Screen { width_px: 240, height_px: DEMO_HEIGHT, status_tile_rows: 3, title_tile_rows: 4, back_tile_rows: 3 };
/// Back's baseline, in the back zone at the bottom of the screen: 24 pixels
/// below the top of its focus box, as every content row; its descent on the
/// screen
const BACK_Y: u16 = DEMO_HEIGHT - 8;

/// the status row: 24-pixel icons, 4 pixels apart, each in tiles of its
/// own, in the corner span of a panel with corners of 45 (x 48 to 191), so
/// on every panel; system state on the right, the battery at the far right;
/// the device's own events on the left, a free tile between the two
/// groups; a space is no icon
const STATUS: &[Item<Demo>] = &[
    // none, warning
    Item::Icon { x: 48, y: 24, id: Level::Warning, icons: " \u{f083}" },
    // none, bluetooth
    Item::Icon { x: 76, y: 24, id: Level::Bluetooth, icons: " \u{e1a7}" },
    // none, signal_cellular_alt_1_bar, _2_bar, signal_cellular_alt
    Item::Icon { x: 112, y: 24, id: Level::Signal, icons: " \u{ebdf}\u{ebe3}\u{e202}" },
    // none, network_wifi_1_bar, _2_bar, _3_bar, wifi
    Item::Icon { x: 140, y: 24, id: Level::Wifi, icons: " \u{ebe4}\u{ebd6}\u{ebe1}\u{e63e}" },
    // battery_0_bar .. battery_6_bar, battery_full, battery_charging_full
    Item::Icon { x: 168, y: 24, id: Level::Battery, icons: "\u{ebdc}\u{f09c}\u{f09d}\u{f09e}\u{f09f}\u{f0a0}\u{f0a1}\u{e1a5}\u{e1a3}" },
];

const SPEEDS: &[&str] = &["9600", "19200", "38400", "57600", "115200", "230400", "460800", "921600"];

/// the forms, after forms_en.c and forms_zh.c, on the grid of SKILL.md: the
/// title at baseline 48, the content rows at 80, 112, 144, 176, Back at
/// BACK_Y, centred, clear of rounded corners; labels at x 8, the fields in
/// the right column
macro_rules! demo_ui {
    ($name:ident, $main:expr, [$set:expr, $ser:expr, $about:expr],
     [$settings:expr, $language:expr, $backlight:expr, $brightness:expr, $sleep:expr, $back:expr],
     [$serial:expr, $baud:expr, $stop:expr],
     [$abouttitle:expr, $vram:expr]) => {
        const $name: Ui<Demo> = Ui {
            forms: &[
                Form {
                    id: Page::Main,
                    items: &[
                        Item::Label { x: 8, y: 48, text: $main },
                        Item::Button { x: 8, y: 80, text: $set, action: Action::Goto(Page::Settings), width: Width::Full },
                        Item::Button { x: 8, y: 112, text: $ser, action: Action::Goto(Page::Serial), width: Width::Full },
                        Item::Button { x: 8, y: 144, text: $about, action: Action::Goto(Page::About), width: Width::Full },
                    ],
                },
                Form {
                    id: Page::Settings,
                    items: &[
                        Item::Label { x: 8, y: 48, text: $settings },
                        Item::Label { x: 8, y: 80, text: $language },
                        Item::Option { x: 128, y: 80, id: Sel::Language, width: 96, options: &["English", "中文"] },
                        Item::Label { x: 8, y: 112, text: $backlight },
                        Item::Check { x: 200, y: 112, id: Flag::Backlight, text: "" },
                        Item::Label { x: 8, y: 144, text: $brightness },
                        Item::Bar { x: 152, y: 144, id: Num::Brightness, min: 0, max: 16, step: 1, width: 74, scale: 1, wrap: false, value: false },
                        Item::Label { x: 8, y: 176, text: $sleep },
                        Item::Check { x: 200, y: 176, id: Flag::Sleep, text: "" },
                        Item::Button { x: 120, y: BACK_Y, text: $back, action: Action::Back, width: Width::Min },
                    ],
                },
                Form {
                    id: Page::Serial,
                    items: &[
                        Item::Label { x: 8, y: 48, text: $serial },
                        Item::Label { x: 8, y: 80, text: $baud },
                        Item::Option { x: 128, y: 80, id: Sel::Speed, width: 96, options: SPEEDS },
                        Item::Label { x: 8, y: 112, text: $stop },
                        Item::Radio { x: 128, y: 112, id: Sel::StopBits, value: 0, text: "1" },
                        Item::Radio { x: 184, y: 112, id: Sel::StopBits, value: 1, text: "2" },
                        Item::Button { x: 120, y: BACK_Y, text: $back, action: Action::Back, width: Width::Min },
                    ],
                },
                Form {
                    id: Page::About,
                    items: &[
                        Item::Label { x: 8, y: 48, text: $abouttitle },
                        Item::Text { x: 8, y: 80, label: $vram, id: Txt::Vram },
                        Item::Button { x: 120, y: BACK_Y, text: $back, action: Action::Back, width: Width::Min },
                    ],
                },
            ],
            font: TEXT,
            icons: ICONS,
            status: STATUS,
            line_tile_rows: 4,
        };
    };
}

demo_ui!(UI_EN, "MAIN MENU", ["Settings", "Serial", "About"],
    ["SETTINGS", "Language", "Backlight", "Brightness", "Sleep", "Back"],
    ["SERIAL", "Baud rate", "Stop bits"],
    ["ABOUT", "VRAM"]);
demo_ui!(UI_ZH, "主菜单", ["设置", "串口", "关于"],
    ["设置", "语言", "背光", "亮度", "休眠", "返回"],
    ["串口", "波特率", "停止位"],
    ["关于", "显存"]);
