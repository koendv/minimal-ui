// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

// The demo menu (minimal-ui-demo/demo/forms.rs) on the round GC9A01, the
// whole glass, 240 x 240, by SKILL.md and STYLE.md: the same state, its
// App and its forms, in two languages; the places of SKILL.md's GC9A01
// layout, the widest rows in the middle. Against the demo: Back on every
// form but the first, ABOUT's "Main menu" too; three status icons; the Bar
// and the radio buttons moved in from the edge. The feature round of main.rs,
// included after `mod fonts` with TEXT and ICON_FONT (24-pixel icons).

use minimal_ui::{Action, App, Edit, Font, Form, Item, Ui, Width};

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
    Code,
    Response,
    Screen,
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
    // as the demo: no edit mode, select and up and down step a value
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
        if let Txt::Vram = id {
            // tenths of a KB, rounded: 1215 bytes 1.2 KB
            let t = (self.vram * 10 + 512) >> 10;
            // without core::fmt: number(), as the crate
            let mut d = [0; 10];
            let _ = out.write_str(minimal_ui::number(t / 10, minimal_ui::Base::Dec, 1, &mut d));
            let _ = out.write_str(".");
            let _ = out.write_str(minimal_ui::number(t % 10, minimal_ui::Base::Dec, 1, &mut d));
            let _ = out.write_str(" KB");
        }
        let _ = (Txt::Code, Txt::Response, Txt::Screen);
    }
    fn level(&mut self, id: Level) -> u8 {
        let [battery, signal, wifi, bluetooth, warning] = self.status;
        match id {
            Level::Battery => battery % 9,
            Level::Signal => signal % 4,
            Level::Wifi => wifi % 5,
            Level::Bluetooth => bluetooth,
            Level::Warning => warning,
        }
    }
}

const TEXT: Font = Font(&fonts::TEXT);
const ICONS: Font = Font(&fonts::ICON_FONT);

// three places only on the round glass (80, 108, 136): signal, Wi-Fi and the
// battery; the warning and Bluetooth are left out of the status row, their ids
// kept in the state
const _: [Level; 2] = [Level::Warning, Level::Bluetooth];

/// the status row of the GC9A01: the upper 8 pixel rows empty, 24-pixel
/// icons on baseline 32, three places 28 apart in the corner span 80..159;
/// a space is no icon
const STATUS: &[Item<Demo>] = &[
    // none, signal_cellular_alt_1_bar, _2_bar, signal_cellular_alt
    Item::Icon { x: 80, y: 32, id: Level::Signal, icons: " \u{ebdf}\u{ebe3}\u{e202}" },
    // none, network_wifi_1_bar, _2_bar, _3_bar, wifi
    Item::Icon { x: 108, y: 32, id: Level::Wifi, icons: " \u{ebe4}\u{ebd6}\u{ebe1}\u{e63e}" },
    // battery_0_bar .. battery_6_bar, battery_full, battery_charging_full
    Item::Icon { x: 136, y: 32, id: Level::Battery, icons: "\u{ebdc}\u{f09c}\u{f09d}\u{f09e}\u{f09f}\u{f0a0}\u{f0a1}\u{e1a5}\u{e1a3}" },
];

const SPEEDS: &[&str] = &["9600", "19200", "38400", "57600", "115200", "230400", "460800", "921600"];

/// the forms of forms_en.c and forms_zh.c on the round GC9A01: title at
/// x 40, baseline 56; content baselines 88, 120, 152, 184, labels from
/// x 16, 8, 8, 24 (the circle's span), a right-column field moved left by
/// the label's indent less 8; Back centred, Width::Min at x 120, baseline 224
macro_rules! demo_ui {
    ($name:ident, $main:expr, [$set:expr, $serial:expr, $about:expr],
     [$settings:expr, $language:expr, $backlight:expr, $brightness:expr, $sleep:expr, $back:expr],
     [$serialtitle:expr, $baud:expr, $stop:expr],
     [$abouttitle:expr, $vram:expr, $code:expr, $response:expr, $full:expr]) => {
        const $name: Ui<Demo> = Ui {
            forms: &[
                Form {
                    id: Page::Main,
                    items: &[
                        Item::Label { x: 40, y: 56, text: $main },
                        Item::Button { x: 16, y: 88, text: $set, action: Action::Goto(Page::Settings), width: Width::Full },
                        Item::Button { x: 8, y: 120, text: $serial, action: Action::Goto(Page::Serial), width: Width::Full },
                        Item::Button { x: 8, y: 152, text: $about, action: Action::Goto(Page::About), width: Width::Full },
                    ],
                },
                Form {
                    id: Page::Settings,
                    items: &[
                        Item::Label { x: 40, y: 56, text: $settings },
                        // re-ordered for the circle: "Language" (112 px) does not fit row 1 before its
                        // Option (labels from 16, the Option's tiles from 112); Backlight and Brightness
                        // (most used) first, Language in a middle row, Sleep in row 4
                        Item::Label { x: 16, y: 88, text: $backlight },
                        Item::Check { x: 192, y: 88, id: Flag::Backlight, text: "" },
                        // Brightness moved here from VALUES, beside Backlight: one form a subject, the display
                        Item::Label { x: 8, y: 120, text: $brightness },
                        // x 144, width 66, not x 152, width 74: there its focus box reaches x 239, past the
                        // circle's span (8..231); here 136..231, a free tile after the label
                        Item::Bar { x: 144, y: 120, id: Num::Brightness, min: 0, max: 16, step: 1, width: 66, scale: 1, wrap: false, value: false },
                        Item::Label { x: 8, y: 152, text: $language },
                        Item::Option { x: 128, y: 152, id: Sel::Language, width: 96, options: &["English", "中文"] },
                        Item::Label { x: 24, y: 184, text: $sleep },
                        Item::Check { x: 184, y: 184, id: Flag::Sleep, text: "" },
                        Item::Button { x: 120, y: 224, text: $back, action: Action::Back, width: Width::Min },
                    ],
                },
                Form {
                    id: Page::Serial,
                    items: &[
                        // the title "VALUES" renamed "SERIAL": the form holds the serial port only
                        Item::Label { x: 40, y: 56, text: $serialtitle },
                        // the two rows in the middle rows 2 and 3, row 1 empty: "Baud rate" (110 px) and
                        // "Stop bits" (100 px) do not fit row 1 before their fields (tiles from 112)
                        Item::Label { x: 8, y: 120, text: $baud },
                        Item::Option { x: 128, y: 120, id: Sel::Speed, width: 96, options: SPEEDS },
                        Item::Label { x: 8, y: 152, text: $stop },
                        // x 120 and 176, not 128 and 184: at 184 the second one's tiles reach x 239, past the
                        // circle's span (8..231)
                        Item::Radio { x: 120, y: 152, id: Sel::StopBits, value: 0, text: "1" },
                        Item::Radio { x: 176, y: 152, id: Sel::StopBits, value: 1, text: "2" },
                        Item::Button { x: 120, y: 224, text: $back, action: Action::Back, width: Width::Min },
                    ],
                },
                Form {
                    id: Page::About,
                    items: &[
                        Item::Label { x: 40, y: 56, text: $abouttitle },
                        // Code, Response and Full screen show nothing: text() writes only Vram
                        Item::Text { x: 16, y: 88, label: $vram, id: Txt::Vram },
                        Item::Text { x: 8, y: 120, label: $code, id: Txt::Code },
                        Item::Text { x: 8, y: 152, label: $response, id: Txt::Response },
                        Item::Text { x: 24, y: 184, label: $full, id: Txt::Screen },
                        // "Main menu" (Goto Main) replaced by Back, as on every other form
                        Item::Button { x: 120, y: 224, text: $back, action: Action::Back, width: Width::Min },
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
    ["ABOUT", "VRAM", "Code", "Response", "Full screen"]);
demo_ui!(UI_ZH, "主菜单", ["设置", "串口", "关于"],
    ["设置", "语言", "背光", "亮度", "休眠", "返回"],
    ["串口", "波特率", "停止位"],
    ["关于", "显存", "程序", "响应", "全屏"]);
