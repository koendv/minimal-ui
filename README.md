# minimal-ui

_Anti-aliased colour menus in 2.1 to 2.5 KB of RAM at 2 bpp, written as typed Rust forms (KB = 1024 bytes)._

https://github.com/user-attachments/assets/1ee01054-e872-4254-b458-5caf5f7ac49b

PY32F030, 48 MHz, ST7789, 240 × 280. 2.2 KB of RAM for the menu.

minimal-ui is a `no_std` Rust library for anti-aliased menus on small processors and small SPI displays with an ST7789, ILI9341 or GC9A01 controller.

[An agent writes the menu](#designing-a-user-interface-with-an-ai-agent), the compiler checks the layout, and measurements on the board show whether the menu meets the goal. The designer can focus on the application itself.

The menu library is frugal but sufficient. Fields are buttons, checkboxes, radio buttons, options, numbers, bars, lists and pictures. Input is from pushbuttons, a rotary encoder or touch.

Try the demo menu on the PC, without hardware:

```sh
git clone https://github.com/koendv/minimal-ui
cd minimal-ui/minimal-ui-demo
cargo run --example preview -- n s v
```

[Getting started](#getting-started), [preview on the PC](#preview).

## Motivation

The goal was a menu system where an agent can write a better menu than I can.

I want to state a goal, for example: "Respond in less than 100 ms, using less than 4 KB of RAM." The agent has to achieve the goal, or tell me where the menu fails to meet the goal.

An agent can only do so if the result can be measured: by the compiler, on the PC and on the board.

A test case is a [PY32F030](https://oshwlab.com/koendv/project_naxnomsv), a Cortex-M0+ with 8 KB of RAM. The menu updates the whole screen in 94 ms, and uses 2215 bytes of RAM.

Anti-aliasing makes text easy to read, in English and Chinese, on inexpensive, readily available colour displays.

minimal-ui builds on ideas from [u8g2](https://github.com/olikraus/u8g2) and MUI, the menu system of u8g2: draw in small strips, and describe the menu as constant data in flash. In parallel, I had been working on hardware acceleration for SPI displays: [clut-dma](https://github.com/koendv/clut-dma). minimal-ui is also a test platform to measure the benefits of hardware colour expansion.

Design rules:

- Favour flash over RAM.
- Favour compile-time checks over run-time work.
- Use CPU only when there is work to do.
- Compile for Arm and RISC-V, to avoid hidden assumptions about the processor architecture.
- Port to a small, slow processor, the PY32F030, where wasted RAM or CPU time is easy to see.
- No floating point.
- No multiplications or divisions in the inner loops, even if the processor has the hardware.

## Architecture

A conventional frame buffer for a 240 × 280 display in RGB565 takes 134400 bytes of RAM. On a well-designed system, there is enough RAM and CPU to do the job, but not so much that the designer can afford to be wasteful. So the RAM used by the display is worth optimizing.

A simple solution is a 1 bit per pixel (bpp) bitmap. When expanding a black-and-white bitmap to RGB565, the data sent to the display is 16 times larger than the bitmap in RAM. 16:1 is excellent compression, but the colour of the display is not used.

Look at a user interface on a computer screen. There are rectangular areas with the same foreground and background colours. For a user interface, the colour resolution can be lower than the pixel resolution.

One pair of foreground and background colours is assigned to each 8 × 8 pixel tile. A tile size of 8 × 8 works well for characters of 16 and 24 pixels.

To save RAM, each tile stores a 4-bit index into a colour look-up table of 16 foreground/background pairs. This way, colour is added to the monochrome bitmap, for a total of 1.0625 bits per pixel. The colour look-up table is stored in flash. [u8g2 was patched](https://github.com/olikraus/u8g2/issues/2805) to use this 1 bpp colour scheme.

A yellow and blue OLED demonstrates how even a very limited colour capability can improve a user interface. In minimal-ui, colour is functional. Colour makes the selected menu item stand out, or draws attention to the field being edited. Anything in colour requires attention.

### Anti-aliasing

Characters at **1 bpp** have a staircase effect on sloping lines. Anti-aliasing uses intermediate colours to smooth the edges.

By default, minimal-ui uses **2 bpp**, giving four levels of ink: 0, ⅓, ⅔ and 1. If the foreground and background colours are known, the intermediate colours can be calculated before compilation.

Each 8 × 8 tile retains its 4-bit colour index. Including the tile map, the image takes 2.0625 bits per pixel. The pixel value selects one of four RGB colours:

- background
- ⅔ background + ⅓ foreground
- ⅓ background + ⅔ foreground
- foreground

The colour look-up table becomes an array of 64 RGB colours, four colours for each of the 16 tile colour indices. The blends are calculated in linear light. The table is stored in flash. No run-time colour calculations are needed. The utility `tools/minimal-ui-theme` calculates the colour tables and can be used to make custom themes.

Horizontal and vertical strokes aligned with the pixel grid need no anti-aliasing. Sloping strokes benefit most from anti-aliasing. Chinese characters with horizontal and vertical strokes are easier to render at low resolutions than characters with slightly slanted strokes. This was one of the reasons for choosing Noto Sans CJK.

For Chinese, 24-pixel characters with anti-aliasing seem to be a good compromise between legibility and screen space. The same may hold for other scripts with complex character shapes.

### Pictures

Now consider drawing a picture, for example an oscilloscope trace. The four levels of ink used for anti-aliased characters can also be used to draw anti-aliased lines and circles. Xiaolin Wu's paper [An Efficient Antialiasing Technique](https://experts.mcmaster.ca/scholarly-works/1909029) describes both. Michael Abrash [explains the line algorithm](https://github.com/jagregory/abrash-black-book/blob/master/src/chapter-42.md), with code.

![Oscilloscope at 2 bpp](docs/oscilloscope-2bpp.png)

The limitations of colour per tile can be seen in the falling stars demo, drawn with Adafruit GFX. Where two stars of different colours share a tile, both stars have the same colour within that tile.

![Falling stars at 1 bpp with a tile map](docs/falling-stars.gif)

The [falling stars demo](https://github.com/koendv/clut-dma/blob/main/fpga/tang_nano_20k_arm/README.md#falling-stars-demo) draws 24 stars of 16 × 16 pixels, with colour per 8 × 8 tile. The animation comes from a simulation of the demo.

Graphs in colour need colour per pixel. A frugal choice is **4 bpp**, giving 16 colours for the whole screen.

Four colours are needed for anti-aliased text and four for anti-aliased text with focus. In minimal-ui, the menu uses the 16 entries of the colour look-up table. Pictures at 4 bpp can use the text and focus colours, sufficient for a simple graph, for example a dual-channel oscilloscope. Pictures at 2 bpp use the text colour.

For more intricate drawings, **8 bpp** is available, giving up to 256 colours. Colour gradients become possible, for example in a spectrum waterfall. Pictures converted beforehand to indexed colour can also be displayed.

At 8 bpp, each pixel takes one byte of RAM. The application can define colours for pictures in the theme. The colour look-up table can be stored in flash and needs only as many entries as there are colours in use.

![Oscilloscope at 8 bpp](docs/oscilloscope.gif)

### The menu

In minimal-ui, the description of a menu is a Rust constant of type `Ui`. The forms are stored in flash and can be checked at compile time.

The values shown by the menu are variables in the application. Each field identifies a variable by a typed identifier.

Consider changing the temperature of a soldering iron. The form and the temperature field are constants. The application stores the set temperature in a variable. Changing the set temperature changes the variable.

```rust
Form {
    id: Page::Iron,
    items: &[
        Item::Label { x: 8, y: 48, text: "SOLDERING IRON" },
        Item::Label { x: 8, y: 80, text: "Heater" },
        Item::Check { x: 200, y: 80, id: Flag::Heater, text: "" },
        Item::Label { x: 8, y: 112, text: "Set (°C)" },
        Item::Number { x: 184, y: 112, id: Num::Temperature, min: 100, max: 450, step: 5, wrap: false, format: Format::Decimal },
        Item::Button { x: 48, y: 272, text: "Back", action: Action::Back, width: Width::Full },
    ],
}
```

The temperature changes in steps of 5 °C, and stops at 100 °C and 450 °C.

The menu receives events:

- next, previous, select: navigate and select fields.
- up, down: change values.
- back: go back one form.
- home: go to the initial form.

Input from pushbuttons, a rotary encoder or a touch panel is translated into menu events.

```rust
loop {
    let event = buttons.next_event();
    menu.update(event, &mut state)?;
}
```

There is no periodic timer tick. The menu consumes no CPU time between calls. The crate needs no task, no executor and no heap allocation.

The menu state is small: the current form, the field with focus, the edit state and a small stack of previously visited forms.

### Drawing and updating the display

If the application can wait until `menu.update()` has updated the display, a frame buffer of the whole screen is unnecessary. The menu draws and sends the screen in small strips. Once the update has finished, the contents of the buffers are of no further use.

With one bitmap buffer, the CPU draws a strip and waits until the strip has been sent to the display before drawing the next strip in the same buffer.

With clut-dma hardware and two bitmap buffers, the CPU can draw one strip while the hardware expands the colours and sends the other strip to the display. Drawing and sending overlap.

With software colour expansion, the transmit buffers hold RGB pixels. In RGB444, one pixel row of 240 pixels takes 360 bytes. With two transmit buffers of 360 bytes each, DMA can send one pixel row while the CPU expands the colours of the next row.

At 2 bpp, a strip is one or more tile rows. The bitmap can hold one tile row at a time, as in u8g2. For a display 240 pixels wide:

- Bitmap of eight pixel rows: 480 bytes.
- Tile map: 15 bytes.
- Two DMA transmit buffers of one pixel row each, in RGB444: 720 bytes.

Total display memory: 1215 bytes. The application supplies the buffers. The buffers can live on the stack and remain allocated for the lifetime of the menu.

At 4 and 8 bpp, the screen is drawn in strips of pixel rows. The number of rows per strip is chosen at compile time.

### Partial screen updates

The easiest way to improve display response time is to update only what has changed.

When minimal-ui processes an event, for example when the user touches the screen, the menu records the highest and lowest pixel row affected by the event. The display update is a single rectangular block of pixel rows, across the width of the display.

A more sophisticated solution, sending only the rows and columns that changed, was implemented and measured. The improvement in response time did not justify the added complexity, so the change was reverted.

The user interface is for humans. The rule of thumb used during development:

- Under 50 ms: optimize for code size.
- Over 100 ms: optimize for speed.
- Between 50 and 100 ms: use engineering judgment.

For many users, 100 ms feels instantaneous. Below 100 ms, diminishing returns apply.

## Measurements

Measurements guide optimization. Measure code size, RAM usage and execution time. Measure the maximum stack depth at least once: have an agent fill the free RAM with a known pattern, walk through all the menus, and see how much of the pattern is left.

The right amount of optimization depends on the cost of development and the number of devices to be produced. Development is paid for once, components are paid for in every device.

### The PY32F030

A Cortex-M0+ at 48 MHz, with 64 KB flash and 8 KB RAM.

![The demo menu](docs/py32f030_menu.gif)

The demo has four forms in English and four in Chinese, with anti-aliased text. The display is an ST7789, 240 × 280 pixels, in RGB444, driven by SPI at 24 MHz with DMA.

| | RAM |
|---|---:|
| Bitmap | 480 bytes |
| Tile map | 15 bytes |
| DMA transmit buffers | 720 bytes |
| Menu state | 128 bytes |
| Menu stack | 872 bytes |
| **Total** | **2215 bytes** |

The entire firmware takes 35916 bytes of flash, including the fonts.

Updating the whole screen takes 94 ms. Moving focus takes 25 to 32 ms. The firmware is optimized for size.

The menu uses less than a third of the available RAM.

The same demo on four boards:

| Board | Whole screen update | Focus move |
|---|---|---|
| STM32G0B1, Cortex-M0+ 64 MHz, SPI 32 MHz, 240 × 240 | 40.3 ms | 12.9 ms |
| PY32F030, Cortex-M0+ 48 MHz, SPI 24 MHz, 240 × 280 | 93.8 ms | 26.3 ms |
| AT32F405, Cortex-M4F 216 MHz, SPI 27 MHz, 240 × 280 | 32.4 ms | 7.7 ms |
| ESP32-C3, RISC-V 160 MHz, SPI 40 MHz, 240 × 240 | 27.9 ms | 9.0 ms |

Measured in RGB444, using SPI with DMA, with firmware optimized for size. The times are the slowest of three runs. Focus moves are measured in the main menu. [Results and revisions](OVERVIEW.md#measured), [measurement method](docs/measuring.md).

### arm_can_tool

![arm_can_tool menu](docs/arm-can-tool-menu.gif)

The menus of a [debugger](https://github.com/koendv/arm_can_tool), converted from hand-written C with u8g2 and MUI to agent-generated Rust with minimal-ui. 34 forms, 17 in English and 17 in Chinese.

| | u8g2 + MUI | minimal-ui |
|---|---|---|
| Display | 128 × 128, monochrome | 240 × 280, colour |
| Font | 16 pixels | 24 pixels, anti-aliased |
| RAM for the menu | 3.2 KB | 2.3 KB |
| Flash, menu without fonts | 24 KB | 20 KB |
| Flash, fonts | 8 KB | 21 KB |

- AT32F405 at 216 MHz, ST7789, RGB444, SPI at 27 MHz with DMA.
- Worst-case screen update: 38 ms.
- Whole firmware: 54392 bytes of flash, 3.5 KB of RAM.
- A Chinese character takes on average 143 bytes of flash.

[Detailed measurements](docs/arm-can-tool-stats.md), [comparison with u8g2](docs/u8g2-comparison.md).

### Hardware acceleration

[clut-dma](https://github.com/koendv/clut-dma) (colour look-up table, direct memory access) is a hardware peripheral for Arm and RISC-V. clut-dma reads a bitmap from memory, looks up the RGB colours in a table and sends the RGB data over SPI to the display. The colour expansion needs no RGB transmit buffers. The hardware addition is small: about 7000 gate equivalents, no multipliers, no block RAM.

With clut-dma, a whole-screen update is 2.1 to 2.8 times faster than in software, and within 3 ms of the minimum set by the SPI clock:

| Processor | SPI | Depth | Software | clut-dma | SPI minimum |
|---|---:|---:|---:|---:|---:|
| Cortex-M1, 54 MHz | 27 MHz | 2 bpp | 71.4 ms | 28.3 ms | 25.6 ms |
| | | 4 bpp | 71.6 ms | 28.3 ms | 25.6 ms |
| | | 8 bpp | 73.8 ms | 26.6 ms | 25.6 ms |
| GoRV32, 24 MHz | 12 MHz | 2 bpp | 134.6 ms | 59.2 ms | 57.6 ms |
| | | 4 bpp | 122.5 ms | 59.3 ms | 57.6 ms |
| | | 8 bpp | 124.9 ms | 59.1 ms | 57.6 ms |

Measured on a Tang Nano 20K FPGA, with the same menu on a 240 × 240 display in RGB444. At 2 bpp, both use a bitmap of two tile rows. At 4 and 8 bpp, software uses one strip of eight pixel rows, and clut-dma two strips in ping-pong. [Detailed measurements](OVERVIEW.md#the-tang-nano-20k-at-2-4-and-8-bpp).

Two ways to use clut-dma:

- **The fastest display update:** two small buffers. The CPU draws one strip while clut-dma sends the other. These are the times in the table.
- **The least CPU time:** a bitmap of the whole screen, 14.5 KB at 2 bpp. clut-dma can send the bitmap unattended, and signals the end with an interrupt. The [speed gauge demo](https://github.com/koendv/clut-dma/blob/main/fpga/tang_nano_20k_arm/README.md#speed-gauge-demo) of clut-dma works this way: 30 to 32 frames per second, with the CPU 3.4 to 8.6 % busy. In minimal-ui, `menu.update()` waits until the screen has been sent.

Colour expansion is simple enough to implement in hardware: fetch data from memory and rearrange bits. There is no alpha blending, because the colours are calculated before compilation.

Hardware or software colour expansion is a compile-time setting. Both send the same bytes to the display. The output was checked over a walk of 43 keys through the menu, with a logic analyzer on the SPI, and in [simulation](docs/measuring.md#clut_dmas-rtl).

## Designing a user interface with an AI agent

The designer specifies the intent: what the device should do, and the goal the menu has to meet. The agent turns that intent into a user interface. The menu system was written by an AI agent, and is designed for menus written by AI agents.

### What the agent reads

- [AGENTS.md](AGENTS.md): the repository, the commands and the rules.
- [SKILL.md](SKILL.md): a step-by-step recipe for agents.
- [STYLE.md](STYLE.md): the rules for designing a menu.
- [template/](template/): a starting point.

For the user, a consistent style makes the menu predictable. For the designer, a style guide allows giving general rules instead of adjusting individual forms and fields.

This README does not contain a list of API calls, because the designer does not need that list.

### What the agent writes

The agent writes the [forms](#the-menu): what appears on the screen, where the fields are placed, which application variables the fields access, and what actions the buttons perform. The crate handles drawing, navigation and editing.

A form may contain simple graphics, drawn using anti-aliased lines, arcs and rectangles. A conventional graphics API often has drawing state: the current pen, line thickness and colour. In minimal-ui, each drawing call specifies the geometry and the ink. An agent can understand a drawing call without having to reconstruct the drawing state from previous calls.

### What the agent gets back

Every step gives the agent feedback, the quickest first.

**The compiler** checks the layout. An error in the layout, or in the paths through the forms, causes a build error:

```rust
const _: () = assert!(minimal_ui::check(&UI, &SCREEN));
```

**The [preview on the PC](#preview)** shows the screens as text: Braille dots for black and white, a PNM image file for colour. An agent works with text input and text output.

**The board** shows what really happens:

- A serial console, or RTT (Real-Time Transfer, through the debug probe), to send keys and read results.
- A CMSIS-DAP probe, to load firmware and inspect memory.
- If timing is a concern, a logic analyzer, to see what the display receives, and when.

### Tools

An agent can write tools to automate tests and measurements on the board. Write the tools in separate sessions. Debugging a tool fills the session with details that have nothing to do with the problem at hand. A finished tool is a single command, with a short, readable output.

Examples: [board_bench.py](tools/board_bench.py), [fpga_wire.py](tools/fpga_wire.py).

### Example

The following is a prompt given to an agent to develop a user interface for a simple device.

**Prompt:**

```
Do not generate, first discuss.
Build a working Rust firmware application using minimal-ui.
Follow AGENTS.md and SKILL.md, and start from template/.
Board is WeAct STM32F411, SPI display is ST7789 240 × 320, and console uses USB serial.
Use hardware SPI for the display.
Use the onboard LED.
Start on a single page titled BLINK LED with one setting, Rate.
Rate setting choices are Off, 1 per second, 2 per second, and 4 per second, with Off as the default.
Use a timer, duty cycle 50%, for the LED so blinking continues while the console waits for input.
Debounce the onboard USER key.
Pressing the USER key moves to the next rate, in circular fashion.
Apply each change immediately.
Goal: respond in less than 100 ms, using less than 4 KB of RAM for the menu.
Measure both on the board.
If the goal is not met, tell me where and why.
Using the console, press n to move to the next rate and p to move to the previous one.
n and p wrap, like the USER key.
Assess feasibility.
List any missing hardware details.
Propose display wiring and ask for confirmation.
Show me a preview of the menu.
Always ask before flashing the board.
Walk through all settings and use the console screendump to test the firmware on the board.
Ask the user to confirm what you cannot see, e.g. LED blink rates.
Is my intent clear?
```

Follow the pattern of the example prompt: postpone code generation until the agent has clearly understood the intent.

Refine the prompt until intent is clear.

**Prompt:**

```
Do any questions remain?
```

If information is missing, an agent fills the gaps with assumptions. Ask whether more data is needed.

**Prompt:**

```
Do you need more data?
```

When all questions have been answered, start code generation.

**Prompt:**

```
Proceed.
```

## Getting started

The crate is available from git, not from crates.io. The API may still change.

Give the agent access to the repository and describe what the device should do. Ask the agent to read [SKILL.md](SKILL.md) and start from [template/](template/).

By hand: copy [template/](template/), and point the two dependencies in its `Cargo.toml` to the repository:

```toml
[dependencies]
# sim: the preview on the PC; leave it out on the microcontroller
minimal-ui = { git = "https://github.com/koendv/minimal-ui", features = ["sim"] }

[build-dependencies]
minimal-ui-fonts = { git = "https://github.com/koendv/minimal-ui" }
```

The application needs a build step to convert the fonts. The build step keeps all printable ASCII characters, the characters used by the forms and any extra run-time characters declared by the application. The first build downloads the fonts to `~/.cache/minimal-ui`. If the build cannot download the fonts from GitHub, run `sh fonts/download.sh`.

## Preview

The same menu can be run on the PC and on the microcontroller. The PC preview models the display controller, so the preview shows the pixels the display receives. An agent can design and check a menu before the hardware is available.

Run the demo on the PC:

```sh
cd minimal-ui-demo/
cargo run --example preview -- n s v
```

The keys `n s v` mean next, select, view. The screen is printed as [Braille dots](docs/preview-braille.md).

For a colour image of the same form:

```sh
MINIMAL_UI_PNM=. cargo run --example preview -- n s i
```

![Colour screendump](docs/preview.png)

The preview writes `image-01.pnm`. For a list of the commands, run `cargo run --example preview -- --help`.

The same keys can be used on the serial console of the microcontroller. With the optional screendump features, an agent can walk through the menu and compare the screens of the running firmware with the PC preview.

On a device in the field, the serial console can be used for remote support over a low-speed connection. Navigate the menu using console input (`nns`) and print the screen as Braille (`v`). [Example on the PY32F030](boards/py32f030/src/main.rs).

## Licence

Commercial use of the code is allowed without attribution. The fonts in the firmware keep their own licences.

- [MIT No Attribution](LICENSE) (MIT-0) for the project's own code and documentation.
- Apache License 2.0 (Apache-2.0) for the Material Symbols Outlined font.
- SIL Open Font License 1.1 (OFL-1.1) for the Noto Sans CJK SC font.

## Links

- The PY32F030 board is available as an [OSHWLab project](https://oshwlab.com/koendv/project_naxnomsv). [Schematic and PCB](docs/py32f030).
- [clut-dma](https://github.com/koendv/clut-dma): hardware acceleration for minimal-ui.
- [u8g2, branch clut](https://github.com/koendv/u8g2/tree/clut): u8g2 in colour.

