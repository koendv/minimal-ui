# The style of rusty-u8g2

STYLE.md gives the intent and the code style of rusty-u8g2, for a person or an agent who changes the port. README.md describes the crate, the tests and the quirks.

## The intent

rusty-u8g2 is a reference, not a library for applications. The port answers one question: what does the C draw? A later step adapts the drawing into the `Canvas` of minimal-ui and tests the result against the frames of the port.

1. **Faithful before idiomatic.** The Rust follows the C line by line. A reader puts the C file and the Rust file side by side and finds each statement.
2. **No fixes, no improvements.** A bug of u8g2 or mui_2bpp stays in the port. A quirk found goes into the list of README.md. The fix belongs to the adaptation into `Canvas`, in another crate.
3. **The C decides.** A difference between the frame of the port and the frame of the C is a bug of the port. The data in `ref/data` changes only when the list of cases changes.

## The structure

1. **One file per C file.** `src/u8g2/line.rs` is `u8g2_line.c`; `src/mui_2bpp/u8g2_2bpp.rs` is the ported part of `u8g2_2bpp.c`. The functions keep the order of the C file.
2. **One function per C function.** The name is the C name in snake case: `u8g2_DrawLine` is `u8g2_draw_line`. A static C function whose name differs from a public one only in case loses the prefix `u8g2_`: the static `u8g2_draw_circle` is `draw_circle`. A static C function stays private in Rust.
3. **The same arguments, in the same order, with the same types.** The first argument is the struct, `u8g2: &mut U8g2`. An output pointer of the C is a `&mut` reference. A pointer into the buffer is an index into the slice.
4. **The same state in a struct.** Each module has a struct with the fields of the C struct the drawing uses, under the C names. The buffer and the frame are borrowed slices. mui_2bpp's macros of the screen and the page are const parameters of the struct, with associated constants under the macro names.
5. **Direct calls for the function pointers of the C.** u8g2 calls `cb->draw_l90`, `cb->update_dimension`, `cb->update_page_win` and `ll_hvline` through pointers. The port has one rotation and one layout and calls the functions directly. A comment at the call names the pointer of the C.
6. **The display is a frame.** `u8x8_DrawTile` becomes a copy of the tiles into a frame of the whole screen, in the layout of the buffer. Nothing else of u8x8 is ported.

## The types and the arithmetic

1. **The C types.** `u8g2_uint_t` is `U8g2Uint` (`u16`), `u8g2_int_t` is `U8g2Int` (`i16`), `u8g2_long_t` is `U8g2Long` (`i32`). `uint8_t`, `int16_t`, `uint32_t` are `u8`, `i16`, `u32`. Each variable keeps the C type of the C variable.
2. **The declarations of the C.** The variables are declared at the top of the function, as in the C, and assigned later. The crate allows the two clippy lints against the declarations (`needless_late_init`, `assign_op_pattern`).
3. **The integer promotions of the C.** C computes on `u8` and `u16` in `int` and cuts the result on assignment or on a call. The port computes in `i32` where the C computes in `int`, and converts with `as` where the C converts. A comment `// C: ...` marks each place where the result depends on the promotion. The look of an expression is not enough: the real C types decide.
4. **`wrapping_*` where the C relies on the wrap.** Unsigned arithmetic of the C wraps. The port uses `wrapping_add` and `wrapping_sub` where a case with a frame of the C depends on the wrap: a coordinate below 0, a sum past 0xffff, the lengths of a rounded box. Elsewhere the port uses plain operators. The test profile keeps the overflow checks on, so an unexpected wrap panics in the tests.
5. **The evidence decides.** A frame of the C and a panic of the port on an overflow mean: the operation needs `wrapping_*`, with a comment. A panic where the C crashes or hangs is correct.
6. **The asserts of the C.** u8g2 asserts under `__unix` (`dir <= 1`, the end of the buffer). The port keeps each assert as `assert!`.
7. **No `unsafe`, no allocation in the drawing.** The crate forbids `unsafe`. The drawing works on the borrowed slices. The tests and the tools may allocate.

## The comments

1. **A header per file.** The SPDX line, the copyright of the origin, the copyright of the port. The module comment names the C file and the commit.
2. **The origin of each function.** The doc comment starts with the C file and the C function, for example `u8g2_box.c, u8g2_DrawRBox()`, then gives the substance of the C comment.
3. **The C comments in place.** A comment inside a C function stays at the same statement, in Rust syntax.
4. **The differences from the C, named.** A part of the C not ported (the fonts, the tile map, `u8x8_RefreshDisplay()`) is named in the doc comment of the function.

## The formatting

`cargo fmt -p rusty-u8g2`, with the `rustfmt.toml` of the repository (`max_width = 140`). The crate is one of the formatted crates of AGENTS.md.

## The cases and the data

1. **One list of cases.** `src/case.rs` is the only list. The C programs read the list from `cargo run -p rusty-u8g2 --bin cases`; the tests run the list directly. A test compares the list with the lines of `ref/data/*.txt` and asks for `make` when the two differ.
2. **A case is a line.** Operations separated by `; `, each a name and the numbers. The line is also the description of the case. A new operation goes into `src/case.rs`, `ref/u8g2_ref.c` or `ref/mui_2bpp_ref.c`, under the same name.
3. **A change of the list.** Change `src/case.rs`, run `make -C tools/rusty-u8g2/ref`, read `git diff` of `ref/data/*.txt`, run the tests, and commit the list and the data together.
4. **A case on which C crashes or hangs.** `make` stops. Leave the case out of `src/case.rs`, with a comment, and add the case to the quirks of README.md.
5. **A failing test.** The printout shows the case and the frames of the C and of the port. Fix the port, never the data.

## The documents

The documents for people (README.md, STYLE.md) follow the writing rules of the author: plain short sentences, one fact each; no pronouns such as "it", "this" or "they", the noun repeated instead; no em dashes; every number with the conditions of the measurement; sizes in bytes, rounded sizes in KiB. A measurement names the commit or the release, not a date.
