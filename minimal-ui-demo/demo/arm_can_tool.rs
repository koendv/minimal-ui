// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

// The menus of arm_can_tool (applications/u8g2: mui_form_en.c,
// mui_form_zh.c, mui_app.c) as forms of minimal-ui, on the at32f405-app's
// 240 x 280 panel: a title, six rows, the back row. The state is a stand-in
// for arm_can_tool's settings: the values change and nothing else; the
// actions of the forms (store, recall, reset, set clock) work on the
// stand-in, through the hooks App::enter and App::changed, and are noted
// for the console.
//
// Included in a module of its own, after `mod fonts` with TEXT (both
// languages: the string literals of this file) and ICON_FONT:
//     mod tool { include!(".../arm_can_tool.rs"); }

use minimal_ui::{Action, App, Edit, Field, Font, Form, Format, Item, Rows, Screen, Ui, Width};

/// the whole panel, 240 x 280, as SKILL.md's grid: the status row (24
/// pixels, empty), the title, six rows of 32 pixels (baselines 80 to 240),
/// the back row (24 pixels, baseline 277)
pub static SCREEN: Screen = Screen { width_px: 240, height_px: 280, status_tile_rows: 3, title_tile_rows: 4, back_tile_rows: 3 };
const _: () = assert!(minimal_ui::check(&UI_EN, &SCREEN));
const _: () = assert!(minimal_ui::check(&UI_ZH, &SCREEN));

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Page {
    Main,
    Mode,
    Startup,
    Target,
    Serial,
    SerialEnable,
    Can,
    Display,
    Language,
    Settings,
    Recalled,
    Stored,
    ResetDone,
    Utf8,
    About,
    Clock,
    SetClock,
    Reboot,
}

#[derive(Clone, Copy, Debug)]
pub enum Flag {
    CanEnable,
    Attach,
    Memwatch,
    LuaAutoexec,
    Logging,
    Rtt,
    SwoDecode,
    Watchdog,
    Trigger,
    TargetPower,
    TargetOutput,
    FileIo,
    Shell,
    Serial0,
    Serial1,
    Serial2,
    SwapRxdTxd,
    CanLog,
    CanFilter,
    SwapButtons,
}

#[derive(Clone, Copy, Debug)]
pub enum Num {
    Brightness,
    Rotation,
    Sleep,
    Preset,
    Year,
    Month,
    Day,
    Hour,
    Minutes,
}

#[derive(Clone, Copy, Debug)]
pub enum Sel {
    Mode,
    Polling,
    UsbOut,
    Serial0Speed,
    Serial1Speed,
    Serial2Speed,
    CanSpeed,
    Language,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Txt {
    Date,
    FreeRam,
}

#[derive(Clone, Copy, PartialEq)]
pub enum No {}

/// arm_can_tool's settings_struct, the fields of the menu
#[derive(Clone, Copy)]
pub struct Settings {
    pub language: u8,
    pub mode: u8,
    pub polling_interval: u8,
    pub can1_enable: bool,
    pub attach_enable: bool,
    pub memwatch_enable: bool,
    pub lua_autoexec: bool,
    pub logging_enable: bool,
    pub rtt_enable: bool,
    pub swo_decode: bool,
    pub watchdog_enable: bool,
    pub trigger_enable: bool,
    pub tpower_enable: bool,
    pub toutput_enable: bool,
    pub fileio_enable: bool,
    pub shell_enable: bool,
    pub cdc0_out: u8,
    pub serial0_speed: u8,
    pub serial1_speed: u8,
    pub serial2_speed: u8,
    pub serial0_enable: bool,
    pub serial1_enable: bool,
    pub serial2_enable: bool,
    pub swap_rxd_txd: bool,
    pub can1_speed: u8,
    pub can1_log: bool,
    pub canfilter_enable: bool,
    pub screen_brightness: u8,
    pub screen_rotation: i16,
    pub screen_sleep_time: i16,
    pub swap_buttons: bool,
}

/// arm_can_tool's default_settings (settings.c)
pub const DEFAULT_SETTINGS: Settings = Settings {
    language: 0,
    mode: 1, // GDB server
    polling_interval: 5,
    can1_enable: false,
    attach_enable: false,
    memwatch_enable: false,
    lua_autoexec: false,
    logging_enable: false,
    rtt_enable: false,
    swo_decode: false,
    watchdog_enable: false,
    trigger_enable: false,
    tpower_enable: false,
    toutput_enable: true,
    fileio_enable: false,
    shell_enable: false,
    cdc0_out: 0,
    serial0_speed: 6,  // 115200
    serial1_speed: 6,  // 115200
    serial2_speed: 12, // 1000000
    serial0_enable: true,
    serial1_enable: true,
    serial2_enable: true,
    swap_rxd_txd: false,
    can1_speed: 8, // 500000
    can1_log: false,
    canfilter_enable: false,
    screen_brightness: 128, // 50% (arm_can_tool: 192)
    screen_rotation: 3,
    screen_sleep_time: 1,
    swap_buttons: false,
};

/// the presets of the settings (arm_can_tool: 0..15 in the EEPROM)
pub const PRESETS: usize = 16;

/// What a hook did, for the console.
#[derive(Clone, Copy)]
pub enum Hook {
    Enter(Page),
    Changed(Field<Tool>),
}

impl core::fmt::Debug for Hook {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Hook::Enter(p) => write!(f, "enter {p:?}"),
            Hook::Changed(Field::Flag(id)) => write!(f, "changed {id:?}"),
            Hook::Changed(Field::Num(id)) => write!(f, "changed {id:?}"),
            Hook::Changed(Field::Sel(id)) => write!(f, "changed {id:?}"),
            Hook::Changed(Field::List(id)) => match *id {},
        }
    }
}

/// The state: the stand-in for arm_can_tool's settings, its presets, the
/// clock; what the board fills in (the date, the free RAM, the clock); the
/// hooks of the last update.
pub struct Tool {
    pub settings: Settings,
    pub preset: i16,
    pub presets: [Option<Settings>; PRESETS],
    /// year (2 digits), month, day, hour, minutes: the board's clock
    pub clock: [i16; 5],
    /// the clock as the Clock form edits it
    pub edit: [i16; 5],
    /// the build date, as C's __DATE__
    pub date: &'static str,
    /// the free RAM in bytes, as the About form is entered
    pub free_ram: u32,
    /// the board's free RAM now, in bytes, as arm_can_tool's
    /// mui_memory_info asks rt_memory_info: total less used
    pub ram: fn() -> u32,
    /// the hooks of the last update; the board prints and clears them
    pub hooks: [Option<Hook>; 4],
    /// the board's backlight, 0..255: called as Brightness changes, as
    /// arm_can_tool's mui_set_brightness calls u8g2_SetContrast
    pub backlight: fn(u8),
    /// Brightness as the menu shows it: 16 levels, 0..15; the setting is
    /// LEVELS of the level, 1..255, perceptual
    pub brightness: i16,
}

/// The brightness of a level 0..15, perceptual: of w = v + 1, a power of
/// two for each pair of levels, the odd one half as much again, 256 capped
/// at 255: 1, 2, 3, 4, 6, 8, 12, 16, 24, 32, 48, 64, 96, 128, 192, 255.
pub const fn brightness(v: u8) -> u8 {
    let w = v as u16 + 1;
    let p = 1u16 << (w >> 1);
    let p = if w & 1 != 0 { p + p / 2 } else { p };
    if p > 255 { 255 } else { p as u8 }
}

/// The brightness of each of the 16 levels.
pub const LEVELS: [u8; 16] = {
    let mut t = [0u8; 16];
    let mut v = 0;
    while v < 16 {
        t[v] = brightness(v as u8);
        v += 1;
    }
    t
};

/// The level of a brightness 0..255: the nearest of LEVELS.
pub const fn level(brightness: u8) -> i16 {
    let (mut best, mut k) = (0, 1);
    while k < LEVELS.len() {
        if LEVELS[k].abs_diff(brightness) < LEVELS[best].abs_diff(brightness) {
            best = k;
        }
        k += 1;
    }
    best as i16
}

impl Tool {
    pub const fn new(date: &'static str, ram: fn() -> u32, backlight: fn(u8)) -> Self {
        Tool {
            settings: DEFAULT_SETTINGS,
            preset: 0,
            presets: [None; PRESETS],
            clock: [26, 11, 20, 12, 0],
            edit: [26, 11, 20, 12, 0],
            date,
            free_ram: 0,
            ram,
            hooks: [None; 4],
            backlight,
            brightness: level(DEFAULT_SETTINGS.screen_brightness),
        }
    }

    fn note(&mut self, h: Hook) {
        if let Some(slot) = self.hooks.iter_mut().find(|s| s.is_none()) {
            *slot = Some(h);
        }
    }

    /// the hooks noted, oldest first, and cleared
    pub fn take_hooks(&mut self) -> [Option<Hook>; 4] {
        core::mem::take(&mut self.hooks)
    }
}

impl App for Tool {
    type Page = Page;
    type Flag = Flag;
    type Num = Num;
    type Sel = Sel;
    type Txt = Txt;
    type Level = No;
    type List = No;
    type Exit = No;
    type Picture = No;
    type Theme = minimal_ui::DefaultTheme;
    /// a five-way switch in arm_can_tool; touch here: select edits
    const EDIT: Edit = Edit::UpDown;

    fn flag(&mut self, id: Flag) -> &mut bool {
        let s = &mut self.settings;
        match id {
            Flag::CanEnable => &mut s.can1_enable,
            Flag::Attach => &mut s.attach_enable,
            Flag::Memwatch => &mut s.memwatch_enable,
            Flag::LuaAutoexec => &mut s.lua_autoexec,
            Flag::Logging => &mut s.logging_enable,
            Flag::Rtt => &mut s.rtt_enable,
            Flag::SwoDecode => &mut s.swo_decode,
            Flag::Watchdog => &mut s.watchdog_enable,
            Flag::Trigger => &mut s.trigger_enable,
            Flag::TargetPower => &mut s.tpower_enable,
            Flag::TargetOutput => &mut s.toutput_enable,
            Flag::FileIo => &mut s.fileio_enable,
            Flag::Shell => &mut s.shell_enable,
            Flag::Serial0 => &mut s.serial0_enable,
            Flag::Serial1 => &mut s.serial1_enable,
            Flag::Serial2 => &mut s.serial2_enable,
            Flag::SwapRxdTxd => &mut s.swap_rxd_txd,
            Flag::CanLog => &mut s.can1_log,
            Flag::CanFilter => &mut s.canfilter_enable,
            Flag::SwapButtons => &mut s.swap_buttons,
        }
    }

    fn num(&mut self, id: Num) -> &mut i16 {
        match id {
            Num::Brightness => &mut self.brightness,
            Num::Rotation => &mut self.settings.screen_rotation,
            Num::Sleep => &mut self.settings.screen_sleep_time,
            Num::Preset => &mut self.preset,
            Num::Year => &mut self.edit[0],
            Num::Month => &mut self.edit[1],
            Num::Day => &mut self.edit[2],
            Num::Hour => &mut self.edit[3],
            Num::Minutes => &mut self.edit[4],
        }
    }

    fn sel(&mut self, id: Sel) -> &mut u8 {
        let s = &mut self.settings;
        match id {
            Sel::Mode => &mut s.mode,
            Sel::Polling => &mut s.polling_interval,
            Sel::UsbOut => &mut s.cdc0_out,
            Sel::Serial0Speed => &mut s.serial0_speed,
            Sel::Serial1Speed => &mut s.serial1_speed,
            Sel::Serial2Speed => &mut s.serial2_speed,
            Sel::CanSpeed => &mut s.can1_speed,
            Sel::Language => &mut s.language,
        }
    }

    fn text(&mut self, id: Txt, out: &mut dyn core::fmt::Write) {
        let _ = match id {
            Txt::Date => out.write_str(self.date),
            // in KB, rounded up, as mui_memory_info
            Txt::FreeRam => out
                .write_str(minimal_ui::number(self.free_ram.div_ceil(1024), minimal_ui::Base::Dec, 1, &mut [0; 10]))
                .and_then(|_| out.write_str(" KB")),
        };
    }

    /// the actions of the forms, as arm_can_tool's MUI_AUX fields
    fn enter(&mut self, page: Page) {
        match page {
            // mui_clock_get
            Page::Clock => self.edit = self.clock,
            // mui_recall_settings: a preset never stored is reset
            Page::Recalled => {
                self.settings = self.presets[self.preset as usize].unwrap_or(DEFAULT_SETTINGS);
                self.brightness = level(self.settings.screen_brightness);
            }
            // mui_store_settings
            Page::Stored => self.presets[self.preset as usize] = Some(self.settings),
            // mui_reset_settings
            Page::ResetDone => {
                self.settings = DEFAULT_SETTINGS;
                self.brightness = level(self.settings.screen_brightness);
            }
            // mui_clock_set: the clock set; arm_can_tool reboots
            Page::SetClock => self.clock = self.edit,
            // mui_memory_info: the free RAM now
            Page::About => self.free_ram = (self.ram)(),
            _ => {}
        }
        self.note(Hook::Enter(page));
    }

    fn changed(&mut self, field: Field<Self>) {
        // mui_set_brightness: the setting and the backlight at each step
        if let Field::Num(Num::Brightness) = field {
            self.settings.screen_brightness = LEVELS[self.brightness as usize];
            (self.backlight)(self.settings.screen_brightness);
        }
        self.note(Hook::Changed(field));
    }
}

const TEXT: Font = Font(&super::fonts::TEXT);
const ICONS: Font = Font(&super::fonts::ICON_FONT);

const SERIAL_SPEEDS: &[&str] = &[
    "2400", "4800", "9600", "19200", "38400", "57600", "115200", "230400", "460800", "500000", "576000", "921600", "1000000",
    "1152000", "1500000", "2000000", "2500000", "3000000", "3500000", "4000000",
];
const CAN_SPEEDS: &[&str] = &["10000", "20000", "33333", "50000", "83333", "100000", "125000", "250000", "500000", "666666", "800000", "1000000"];
const POLLING_MS: &[&str] = &["1", "2", "5", "10", "20", "50", "100", "200", "500"];
/// each language in its own: "English" 83 pixels, "中文" 48
const LANGUAGES: &[&str] = &["English", "中文"];
/// the OK of the form Language, its second field
pub const LANGUAGE_OK: u8 = 1;

/// the texts of a language
pub struct Texts {
    pub main: [&'static str; 8],
    pub titles: Titles,
    pub ok: &'static str,
    pub back: &'static str,
    pub modes: &'static [&'static str],
    pub startup: [&'static str; 9],
    /// polling ms, output enable, 3.3V power, file i/o, shell command
    pub target: [&'static str; 5],
    /// usb out, serial0, serial1, serial2, Serial Enable, swap rxd txd
    pub serial: [&'static str; 6],
    pub usb_out: &'static [&'static str],
    /// speed, logging, canfilter
    pub can: [&'static str; 3],
    /// Language, Brightness, Rotate, Sleep, Swap buttons
    pub display: [&'static str; 5],
    /// Clock, Preset, Recall, Store, Reset
    pub settings: [&'static str; 5],
    /// recalled, stored, reset
    pub done: [&'static str; 3],
    /// free ram, utf8 test
    pub about: [&'static str; 2],
    /// Year, Month, Day, Hour, Minutes, Set clock
    pub clock: [&'static str; 6],
    /// Release button, to reboot
    pub release: [&'static str; 2],
}

pub struct Titles {
    pub main: &'static str,
    pub mode: &'static str,
    pub startup: &'static str,
    pub target: &'static str,
    pub serial: &'static str,
    pub serial_enable: &'static str,
    pub can: &'static str,
    pub display: &'static str,
    pub language: &'static str,
    pub settings: &'static str,
    pub settings_done: &'static str,
    pub about: &'static str,
    pub clock: &'static str,
    pub set_clock: &'static str,
    pub reboot: &'static str,
}

/// mui_form_en.c
pub const EN: Texts = Texts {
    main: ["Mode", "Startup", "Target", "Serial", "CAN bus", "Display", "Settings", "About"],
    titles: Titles {
        main: "ARM CAN TOOL",
        mode: "MODE",
        startup: "STARTUP",
        target: "TARGET",
        serial: "SERIAL",
        serial_enable: "SERIAL ENABLE",
        can: "CANBUS",
        display: "DISPLAY",
        language: "LANGUAGE",
        settings: "SETTINGS",
        settings_done: "SETTINGS",
        about: "ABOUT",
        clock: "CLOCK",
        set_clock: "SET CLOCK",
        reboot: "REBOOT",
    },
    ok: "OK",
    back: "Back",
    modes: &["CMSIS-DAP", "GDB SERVER", "MASS STORAGE", "LUA SCRIPT"],
    startup: ["CAN bus", "debugger", "memwatch", "lua autoexec", "logging", "rtt", "swo", "watchdog", "trigger"],
    target: ["polling ms", "output enable", "3.3V power", "file i/o", "shell command"],
    serial: ["usb out", "serial0", "serial1", "serial2", "Serial Enable", "swap rxd txd"],
    usb_out: &["serial0", "serial1", "rtt"],
    can: ["speed", "logging", "canfilter"],
    display: ["Language", "Brightness", "Rotate", "Sleep", "Swap buttons"],
    settings: ["Clock", "Preset", "Recall", "Store", "Reset"],
    done: ["recalled", "stored", "reset"],
    about: ["free ram:", "utf8 test"],
    clock: ["Year", "Month", "Day", "Hour", "Minutes", "Set clock"],
    release: ["Release button", "to reboot"],
};

/// mui_form_zh.c
pub const ZH: Texts = Texts {
    main: ["模式", "启动", "目标", "串口", "CAN总线", "显示", "设置", "关于"],
    titles: Titles {
        main: "ARM CAN TOOL",
        mode: "模式",
        startup: "启动",
        target: "目标",
        serial: "串口",
        serial_enable: "串口使能",
        can: "CAN总线",
        display: "显示",
        language: "语言",
        settings: "设置",
        settings_done: "设定",
        about: "关于",
        clock: "时钟",
        set_clock: "设定时钟",
        reboot: "重启",
    },
    ok: "确认",
    back: "返回",
    modes: &["CMSIS-DAP", "GDB服务器", "U盘模式", "LUA脚本"],
    startup: ["CAN总线", "调试器", "内存监视", "自动运行Lua", "日志", "RTT调试", "SWO解码", "看门狗", "触发"],
    target: ["轮询ms", "输出使能", "3.3V供电", "文件读写", "系统命令"],
    serial: ["USB输出", "串口0", "串口1", "串口2", "串口使能", "交换RXD/TXD"],
    usb_out: &["串口0", "串口1", "RTT调试"],
    can: ["波特率", "日志", "CAN过滤"],
    display: ["语言", "亮度", "旋转", "休眠", "互换按键"],
    settings: ["时钟", "预设", "恢复", "保存", "重置"],
    done: ["已恢复", "已保存", "已重置"],
    about: ["剩余内存", "UTF8测试"],
    clock: ["年", "月", "日", "时", "分", "设定时钟"],
    release: ["松开按键", "后重启"],
};

/// the rows: the title at 48, six rows from 80, the back row at 277
const R: [u16; 6] = [80, 112, 144, 176, 208, 240];
const TITLE: u16 = 48;
const BACK: u16 = 277;
/// the x of the buttons of the back row: the start of the corner span, the
/// panel's corners of 45 pixels (SKILL.md, step 0)
const BACK_X: u16 = 48;
/// the right column: a checkbox, an option line, a number
const CHECK_X: u16 = 200;
const OPT_X: u16 = 128;
const OPT_W: u16 = 96;
/// the right edge of the values: of an option line, a checkbox, a number
const RIGHT: u16 = OPT_X + OPT_W;
/// a number right-aligned on RIGHT: its field as wide as the digits of its
/// maximum (wide: "9", "99", "999"), as minimal-ui draws it
const fn num_x(wide: &str) -> u16 {
    RIGHT - (TEXT.text_width(wide) + 1) as u16
}

macro_rules! tool_ui {
    ($name:ident, $t:expr) => {
        pub const $name: Ui<Tool> = Ui {
            forms: &[
                // the main menu: eight entries, six shown
                Form {
                    id: Page::Main,
                    items: &[
                        Item::Label { x: 8, y: TITLE, text: $t.titles.main },
                        Item::Scroll {
                            x: 8,
                            y: R[0],
                            visible: 6,
                            rows: Rows::Items(&[
                                Item::Button { x: 8, y: 0, text: $t.main[0], action: Action::Goto(Page::Mode), width: Width::Full },
                                Item::Button { x: 8, y: 0, text: $t.main[1], action: Action::Goto(Page::Startup), width: Width::Full },
                                Item::Button { x: 8, y: 0, text: $t.main[2], action: Action::Goto(Page::Target), width: Width::Full },
                                Item::Button { x: 8, y: 0, text: $t.main[3], action: Action::Goto(Page::Serial), width: Width::Full },
                                Item::Button { x: 8, y: 0, text: $t.main[4], action: Action::Goto(Page::Can), width: Width::Full },
                                Item::Button { x: 8, y: 0, text: $t.main[5], action: Action::Goto(Page::Display), width: Width::Full },
                                Item::Button { x: 8, y: 0, text: $t.main[6], action: Action::Goto(Page::Settings), width: Width::Full },
                                Item::Button { x: 8, y: 0, text: $t.main[7], action: Action::Goto(Page::About), width: Width::Full },
                            ]),
                        },
                    ],
                },
                // the debug mode: OK reboots in the new mode
                Form {
                    id: Page::Mode,
                    items: &[
                        Item::Label { x: 8, y: TITLE, text: $t.titles.mode },
                        Item::Option { x: 8, y: R[0], id: Sel::Mode, width: 224, options: $t.modes },
                        Item::Button { x: 8, y: R[5], text: $t.ok, action: Action::Goto(Page::Reboot), width: Width::Full },
                        Item::Button { x: BACK_X, y: BACK, text: $t.back, action: Action::Back, width: Width::Full },
                    ],
                },
                // the services at boot: nine, six shown
                Form {
                    id: Page::Startup,
                    items: &[
                        Item::Label { x: 8, y: TITLE, text: $t.titles.startup },
                        Item::Scroll {
                            x: 8,
                            y: R[0],
                            visible: 6,
                            rows: Rows::Items(&[
                                Item::Check { x: 8, y: 0, id: Flag::CanEnable, text: $t.startup[0] },
                                Item::Check { x: 8, y: 0, id: Flag::Attach, text: $t.startup[1] },
                                Item::Check { x: 8, y: 0, id: Flag::Memwatch, text: $t.startup[2] },
                                Item::Check { x: 8, y: 0, id: Flag::LuaAutoexec, text: $t.startup[3] },
                                Item::Check { x: 8, y: 0, id: Flag::Logging, text: $t.startup[4] },
                                Item::Check { x: 8, y: 0, id: Flag::Rtt, text: $t.startup[5] },
                                Item::Check { x: 8, y: 0, id: Flag::SwoDecode, text: $t.startup[6] },
                                Item::Check { x: 8, y: 0, id: Flag::Watchdog, text: $t.startup[7] },
                                Item::Check { x: 8, y: 0, id: Flag::Trigger, text: $t.startup[8] },
                            ]),
                        },
                        Item::Button { x: BACK_X, y: BACK, text: $t.back, action: Action::Back, width: Width::Full },
                    ],
                },
                Form {
                    id: Page::Target,
                    items: &[
                        Item::Label { x: 8, y: TITLE, text: $t.titles.target },
                        Item::Label { x: 8, y: R[0], text: $t.target[0] },
                        Item::Option { x: 176, y: R[0], id: Sel::Polling, width: 48, options: POLLING_MS },
                        Item::Label { x: 8, y: R[1], text: $t.target[1] },
                        Item::Check { x: CHECK_X, y: R[1], id: Flag::TargetOutput, text: "" },
                        Item::Label { x: 8, y: R[2], text: $t.target[2] },
                        Item::Check { x: CHECK_X, y: R[2], id: Flag::TargetPower, text: "" },
                        Item::Label { x: 8, y: R[3], text: $t.target[3] },
                        Item::Check { x: CHECK_X, y: R[3], id: Flag::FileIo, text: "" },
                        Item::Label { x: 8, y: R[4], text: $t.target[4] },
                        Item::Check { x: CHECK_X, y: R[4], id: Flag::Shell, text: "" },
                        Item::Button { x: BACK_X, y: BACK, text: $t.back, action: Action::Back, width: Width::Full },
                    ],
                },
                Form {
                    id: Page::Serial,
                    items: &[
                        Item::Label { x: 8, y: TITLE, text: $t.titles.serial },
                        Item::Label { x: 8, y: R[0], text: $t.serial[0] },
                        Item::Option { x: OPT_X, y: R[0], id: Sel::UsbOut, width: OPT_W, options: $t.usb_out },
                        Item::Label { x: 8, y: R[1], text: $t.serial[1] },
                        Item::Option { x: OPT_X, y: R[1], id: Sel::Serial0Speed, width: OPT_W, options: SERIAL_SPEEDS },
                        Item::Label { x: 8, y: R[2], text: $t.serial[2] },
                        Item::Option { x: OPT_X, y: R[2], id: Sel::Serial1Speed, width: OPT_W, options: SERIAL_SPEEDS },
                        Item::Label { x: 8, y: R[3], text: $t.serial[3] },
                        Item::Option { x: OPT_X, y: R[3], id: Sel::Serial2Speed, width: OPT_W, options: SERIAL_SPEEDS },
                        Item::Button { x: 8, y: R[4], text: $t.serial[4], action: Action::Goto(Page::SerialEnable), width: Width::Full },
                        Item::Button { x: BACK_X, y: BACK, text: $t.back, action: Action::Back, width: Width::Full },
                    ],
                },
                Form {
                    id: Page::SerialEnable,
                    items: &[
                        Item::Label { x: 8, y: TITLE, text: $t.titles.serial_enable },
                        Item::Label { x: 8, y: R[0], text: $t.serial[1] },
                        Item::Check { x: CHECK_X, y: R[0], id: Flag::Serial0, text: "" },
                        Item::Label { x: 8, y: R[1], text: $t.serial[2] },
                        Item::Check { x: CHECK_X, y: R[1], id: Flag::Serial1, text: "" },
                        Item::Label { x: 8, y: R[2], text: $t.serial[3] },
                        Item::Check { x: CHECK_X, y: R[2], id: Flag::Serial2, text: "" },
                        Item::Label { x: 8, y: R[3], text: $t.serial[5] },
                        Item::Check { x: CHECK_X, y: R[3], id: Flag::SwapRxdTxd, text: "" },
                        Item::Button { x: BACK_X, y: BACK, text: $t.back, action: Action::Back, width: Width::Full },
                    ],
                },
                Form {
                    id: Page::Can,
                    items: &[
                        Item::Label { x: 8, y: TITLE, text: $t.titles.can },
                        Item::Label { x: 8, y: R[0], text: $t.can[0] },
                        Item::Option { x: OPT_X, y: R[0], id: Sel::CanSpeed, width: OPT_W, options: CAN_SPEEDS },
                        Item::Label { x: 8, y: R[1], text: $t.can[1] },
                        Item::Check { x: CHECK_X, y: R[1], id: Flag::CanLog, text: "" },
                        Item::Label { x: 8, y: R[2], text: $t.can[2] },
                        Item::Check { x: CHECK_X, y: R[2], id: Flag::CanFilter, text: "" },
                        Item::Button { x: BACK_X, y: BACK, text: $t.back, action: Action::Back, width: Width::Full },
                    ],
                },
                // the display settings, applied as they change (the language
                // at once): Back, no reboot (arm_can_tool: OK reboots)
                Form {
                    id: Page::Display,
                    items: &[
                        Item::Label { x: 8, y: TITLE, text: $t.titles.display },
                        Item::Label { x: 8, y: R[0], text: $t.display[0] },
                        Item::Option { x: 136, y: R[0], id: Sel::Language, width: 88, options: LANGUAGES },
                        Item::Label { x: 8, y: R[1], text: $t.display[1] },
                        Item::Bar { x: 152, y: R[1], id: Num::Brightness, min: 0, max: 15, step: 1, width: 74, scale: 1, wrap: false, value: false },
                        Item::Label { x: 8, y: R[2], text: $t.display[2] },
                        Item::Number { x: num_x("9"), y: R[2], id: Num::Rotation, min: 0, max: 3, step: 1, wrap: true, format: Format::Decimal },
                        Item::Label { x: 8, y: R[3], text: $t.display[3] },
                        Item::Number { x: num_x("99"), y: R[3], id: Num::Sleep, min: 0, max: 30, step: 1, wrap: false, format: Format::Decimal },
                        Item::Label { x: 8, y: R[4], text: $t.display[4] },
                        Item::Check { x: CHECK_X, y: R[4], id: Flag::SwapButtons, text: "" },
                        Item::Button { x: BACK_X, y: BACK, text: $t.back, action: Action::Back, width: Width::Full },
                    ],
                },
                // after a change of the language, in the new one, opened by the
                // application (its menu.goto()), the focus on OK, field
                // LANGUAGE_OK: the option to change it back, OK to the main menu
                Form {
                    id: Page::Language,
                    items: &[
                        Item::Label { x: 8, y: TITLE, text: $t.titles.language },
                        Item::Option { x: 8, y: R[0], id: Sel::Language, width: 224, options: LANGUAGES },
                        Item::Button { x: BACK_X, y: BACK, text: $t.ok, action: Action::Goto(Page::Main), width: Width::Full },
                    ],
                },
                Form {
                    id: Page::Settings,
                    items: &[
                        Item::Label { x: 8, y: TITLE, text: $t.titles.settings },
                        Item::Button { x: 8, y: R[0], text: $t.settings[0], action: Action::Goto(Page::Clock), width: Width::Full },
                        Item::Label { x: 8, y: R[1], text: $t.settings[1] },
                        Item::Number { x: num_x("99"), y: R[1], id: Num::Preset, min: 0, max: PRESETS as i16 - 1, step: 1, wrap: true, format: Format::Decimal },
                        Item::Button { x: 8, y: R[2], text: $t.settings[2], action: Action::Goto(Page::Recalled), width: Width::Full },
                        Item::Button { x: 8, y: R[3], text: $t.settings[3], action: Action::Goto(Page::Stored), width: Width::Full },
                        Item::Button { x: 8, y: R[4], text: $t.settings[4], action: Action::Goto(Page::ResetDone), width: Width::Full },
                        Item::Button { x: BACK_X, y: BACK, text: $t.back, action: Action::Back, width: Width::Full },
                    ],
                },
                Form {
                    id: Page::Recalled,
                    items: &[
                        Item::Label { x: 8, y: TITLE, text: $t.titles.settings_done },
                        Item::Label { x: 8, y: R[0], text: $t.done[0] },
                        Item::Button { x: BACK_X, y: BACK, text: $t.ok, action: Action::Goto(Page::Main), width: Width::Full },
                    ],
                },
                Form {
                    id: Page::Stored,
                    items: &[
                        Item::Label { x: 8, y: TITLE, text: $t.titles.settings_done },
                        Item::Label { x: 8, y: R[0], text: $t.done[1] },
                        Item::Button { x: BACK_X, y: BACK, text: $t.ok, action: Action::Goto(Page::Main), width: Width::Full },
                    ],
                },
                Form {
                    id: Page::ResetDone,
                    items: &[
                        Item::Label { x: 8, y: TITLE, text: $t.titles.settings_done },
                        Item::Label { x: 8, y: R[0], text: $t.done[2] },
                        Item::Button { x: BACK_X, y: BACK, text: $t.ok, action: Action::Goto(Page::Main), width: Width::Full },
                    ],
                },
                // the utf8 test page, without Devanagari and Arabic: no
                // glyphs in Noto Sans CJK SC, no shaping in minimal-ui
                Form {
                    id: Page::Utf8,
                    items: &[
                        Item::Label { x: 8, y: TITLE, text: "Hello" },
                        Item::Label { x: 8, y: R[0], text: "Привет" },
                        Item::Label { x: 8, y: R[1], text: "你好" },
                        Item::Label { x: 8, y: R[2], text: "こんにちは" },
                        Item::Label { x: 8, y: R[3], text: "한국어" },
                        Item::Button { x: BACK_X, y: BACK, text: $t.back, action: Action::Back, width: Width::Full },
                    ],
                },
                Form {
                    id: Page::About,
                    items: &[
                        Item::Label { x: 8, y: TITLE, text: $t.titles.about },
                        Item::Label { x: 8, y: R[0], text: "ARM CAN TOOL" },
                        Item::Text { x: 8, y: R[1], label: "", id: Txt::Date },
                        Item::Text { x: 8, y: R[2], label: $t.about[0], id: Txt::FreeRam },
                        Item::Button { x: 8, y: R[3], text: $t.about[1], action: Action::Goto(Page::Utf8), width: Width::Full },
                        Item::Button { x: BACK_X, y: BACK, text: $t.back, action: Action::Back, width: Width::Full },
                    ],
                },
                // date and time: read from the clock on entering
                Form {
                    id: Page::Clock,
                    items: &[
                        Item::Label { x: 8, y: TITLE, text: $t.titles.clock },
                        Item::Label { x: 8, y: R[0], text: $t.clock[0] },
                        Item::Number { x: num_x("99"), y: R[0], id: Num::Year, min: 0, max: 99, step: 1, wrap: true, format: Format::Padded },
                        Item::Label { x: 8, y: R[1], text: $t.clock[1] },
                        Item::Number { x: num_x("99"), y: R[1], id: Num::Month, min: 1, max: 12, step: 1, wrap: true, format: Format::Padded },
                        Item::Label { x: 8, y: R[2], text: $t.clock[2] },
                        Item::Number { x: num_x("99"), y: R[2], id: Num::Day, min: 1, max: 31, step: 1, wrap: true, format: Format::Padded },
                        Item::Label { x: 8, y: R[3], text: $t.clock[3] },
                        Item::Number { x: num_x("99"), y: R[3], id: Num::Hour, min: 0, max: 23, step: 1, wrap: true, format: Format::Padded },
                        Item::Label { x: 8, y: R[4], text: $t.clock[4] },
                        Item::Number { x: num_x("99"), y: R[4], id: Num::Minutes, min: 0, max: 59, step: 1, wrap: true, format: Format::Padded },
                        Item::Button { x: 8, y: R[5], text: $t.clock[5], action: Action::Goto(Page::SetClock), width: Width::Full },
                        Item::Button { x: BACK_X, y: BACK, text: $t.back, action: Action::Back, width: Width::Full },
                    ],
                },
                // arm_can_tool reboots here, when the button is released,
                // and comes up on the main menu; this board does not: OK
                // goes to the main menu (and check() wants a field)
                Form {
                    id: Page::SetClock,
                    items: &[
                        Item::Label { x: 8, y: TITLE, text: $t.titles.set_clock },
                        Item::Label { x: 8, y: R[0], text: $t.release[0] },
                        Item::Label { x: 8, y: R[1], text: $t.release[1] },
                        Item::Button { x: BACK_X, y: BACK, text: $t.ok, action: Action::Goto(Page::Main), width: Width::Full },
                    ],
                },
                Form {
                    id: Page::Reboot,
                    items: &[
                        Item::Label { x: 8, y: TITLE, text: $t.titles.reboot },
                        Item::Label { x: 8, y: R[0], text: $t.release[0] },
                        Item::Label { x: 8, y: R[1], text: $t.release[1] },
                        Item::Button { x: BACK_X, y: BACK, text: $t.ok, action: Action::Goto(Page::Main), width: Width::Full },
                    ],
                },
            ],
            font: TEXT,
            icons: ICONS,
            status: &[],
            line_tile_rows: 4,
        };
    };
}

tool_ui!(UI_EN, EN);
tool_ui!(UI_ZH, ZH);
