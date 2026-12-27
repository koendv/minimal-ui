// The preview of the user interface: the board's console on the PC.
// `cargo run -- n n s v`: next, next, select, then the screen as braille.
// A character a key, as the board's console (`--help`: the keys); `i` a PNM
// picture, to a file in the directory MINIMAL_UI_PNM if set.

mod fonts {
    include!(concat!(env!("OUT_DIR"), "/fonts.rs"));
}

include!("forms.rs");

/// the screen: 240 x 280, the panel of the boards; the status row and the
/// back zone 24 pixels (3 tile rows), the title 32: six rows of content
/// between, and 8 pixels under the focus box of Back
static SCREEN: minimal_ui::Screen = minimal_ui::Screen { width_px: 240, height_px: 280, status_tile_rows: 3, title_tile_rows: 4, back_tile_rows: 3 };
// the layout checked at compile time: a message names the rule broken
const _: () = assert!(minimal_ui::check(&UI, &SCREEN));

/// the keys, for --help
const HELP: &str = "usage: cargo run -- KEYS
The keys of the board's console, a character each; spaces and other
characters ignored (`n n s v` is `nnsv`):
  n p   next, prev
  s     select
  u d   up, down
  h     home
  r     refresh
  t     the theme: dark, then light again
  v     the screen as braille
  i     the screen as a PNM picture; with MINIMAL_UI_PNM=DIR a file
        DIR/image-NN.pnm, the directory made if missing
Example: cargo run -- n n s v
";

fn main() {
    if std::env::args().any(|a| a == "--help" || a == "-h") {
        print!("{HELP}");
        return;
    }
    let line = std::env::args().skip(1).collect::<Vec<_>>().join(" ");
    let dir = std::env::var("MINIMAL_UI_PNM").ok().map(std::path::PathBuf::from);
    if let Some(d) = &dir {
        std::fs::create_dir_all(d).unwrap();
    }
    let mut state = State::new();
    print!("{}", minimal_ui::sim::preview::<_, 2, 240>(&SCREEN, &UI, &mut state, &line, dir.as_deref()));
}
