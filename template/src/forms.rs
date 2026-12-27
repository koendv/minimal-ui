// The user interface: the state, its ids, the forms. Change it to yours.

use minimal_ui::{Action, App, Edit, Font, Form, Item, Ui, Width};

/// the forms
#[derive(Clone, Copy, PartialEq)]
enum Page {
    Main,
    Lamp,
}
/// the checkboxes: a bool each
#[derive(Clone, Copy)]
enum Flag {
    On,
}
/// the option lines and radio buttons: the index of the choice
#[derive(Clone, Copy)]
enum Sel {
    Colour,
}
/// the status icons: the index of the icon
#[derive(Clone, Copy)]
enum Level {
    Battery,
}
/// a kind of value the forms do not use: an empty enum
#[derive(Clone, Copy, PartialEq)]
enum None_ {}

/// the state of the application
struct State {
    on: bool,
    colour: u8,
    battery: u8,
}

impl State {
    fn new() -> Self {
        State { on: true, colour: 0, battery: 5 }
    }
}

impl App for State {
    type Page = Page;
    type Flag = Flag;
    type Num = None_;
    type Sel = Sel;
    type Txt = None_;
    type Level = Level;
    type List = None_;
    type Exit = None_;
    type Picture = None_;
    type Theme = minimal_ui::DefaultTheme;
    const EDIT: Edit = Edit::UpDown;

    // one method per kind the forms use
    fn flag(&mut self, id: Flag) -> &mut bool {
        match id {
            Flag::On => &mut self.on,
        }
    }
    fn sel(&mut self, id: Sel) -> &mut u8 {
        match id {
            Sel::Colour => &mut self.colour,
        }
    }
    fn level(&mut self, id: Level) -> u8 {
        match id {
            Level::Battery => self.battery,
        }
    }
}

const STATUS: &[Item<State>] = &[
    // battery_0_bar .. battery_6_bar, battery_full
    // system state on the right, the battery at the far right of the corner
    // span: the boards' panel has corners of 45 pixels, x 48 to 191
    Item::Icon { x: 168, y: 24, id: Level::Battery, icons: "\u{ebdc}\u{f09c}\u{f09d}\u{f09e}\u{f09f}\u{f0a0}\u{f0a1}\u{e1a5}" },
];

const UI: Ui<State> = Ui {
    forms: &[
        Form {
            id: Page::Main,
            items: &[
                Item::Label { x: 8, y: 48, text: "MAIN MENU" },
                Item::Button { x: 8, y: 80, text: "Lamp", action: Action::Goto(Page::Lamp), width: Width::Full },
            ],
        },
        Form {
            id: Page::Lamp,
            items: &[
                Item::Label { x: 8, y: 48, text: "LAMP" },
                Item::Label { x: 8, y: 80, text: "On" },
                Item::Check { x: 200, y: 80, id: Flag::On, text: "" },
                Item::Label { x: 8, y: 112, text: "Colour" },
                Item::Option { x: 128, y: 112, id: Sel::Colour, width: 96, options: &["Warm", "Cold"] },
                Item::Button { x: 48, y: 272, text: "Back", action: Action::Back, width: Width::Full },
            ],
        },
    ],
    font: Font(&fonts::TEXT),
    icons: Font(&fonts::ICON_FONT),
    status: STATUS,
    line_tile_rows: 4,
};
