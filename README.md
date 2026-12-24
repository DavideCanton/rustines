# rustines

An (ambitious) project aimed to develop a NES emulator written in Rust.

Stuff implemented:

- [x] 🏃 run roms (mappers 0, 1, 2, 3 implemented)
- [x] 🖌️ ppu
- [x] 🎵 audio
- [x] 🕹️ input handling (~~not the zapper~~ zapper too!)
- [x] 🔧 wasm support
- [x] 📜 scripting engine

The code is poorly documented at the moment.

The emulator has just a simple CLI at the moment.

Uses [pixels](https://docs.rs/pixels/latest/pixels/), [winit](https://docs.rs/winit/latest/winit/) and [cpal](https://docs.rs/cpal/latest/cpal/).

The font used for drawing state messages is [Public Pixel](https://ggbot.itch.io/public-pixel-font).

## Scripting API

The emulator supports basic scripts in [Rhai](https://rhai.rs/).

Scripts are evaluated in a Rhai engine that exposes two global variables: `nes` and `ui`.

The scripting engine is not enabled in wasm builds, only in the desktop one.

### Script Discovery

Scripts are discovered via glob patterns matching `*.rhai` files in a ROM-specific directory:

```text
scripts/{rom_name}/*.rhai
```

For example, for a ROM named `example.nes`, scripts are loaded from `scripts/example.nes/*.rhai`.

All `.rhai` files in the directory are compiled and stored in a **BTreeMap**, which guarantees **deterministic execution order** (lexicographic by filename). Scripts are hot-reloaded: if a file's modification time changes, it is recompiled and reloaded while unchanged scripts are kept in memory.

### `nes` (System)

| Property / Method     | Type         | Description                                 |
| --------------------- | ------------ | ------------------------------------------- |
| `nes.current_frame()` | `INT`        | Returns the current PPU frame number.       |
| `nes.cpu`             | `Cpu`        | CPU register access (see below).            |
| `nes.ram`             | `Ram`        | RAM indexed get/set (`nes.ram[address]`).   |
| `nes.vram`            | `VRam`       | VRAM indexed get/set (`nes.vram[address]`). |
| `nes.ctrl1`           | `Controller` | Controller 1 button state (see below).      |
| `nes.ctrl2`           | `Controller` | Controller 2 button state (see below).      |

#### `nes.cpu` (Cpu)

| Property | Type  | Description                |
| -------- | ----- | -------------------------- |
| `cpu.a`  | `INT` | Accumulator (get/set).     |
| `cpu.x`  | `INT` | X register (get/set).      |
| `cpu.y`  | `INT` | Y register (get/set).      |
| `cpu.p`  | `INT` | Status register (get/set). |
| `cpu.pc` | `INT` | Program counter (get/set). |
| `cpu.sp` | `INT` | Stack pointer (get/set).   |

#### `nes.ram` / `nes.vram`

Both support indexed access: `nes.ram[address]` reads a byte; `nes.ram[address] = value` writes a byte.

#### `nes.ctrl1` / `nes.ctrl2` (Controller)

| Property         | Type   | Description                    |
| ---------------- | ------ | ------------------------------ |
| `a_pressed`      | `bool` | A button state (get/set).      |
| `b_pressed`      | `bool` | B button state (get/set).      |
| `select_pressed` | `bool` | Select button state (get/set). |
| `start_pressed`  | `bool` | Start button state (get/set).  |
| `up_pressed`     | `bool` | D-pad Up state (get/set).      |
| `down_pressed`   | `bool` | D-pad Down state (get/set).    |
| `left_pressed`   | `bool` | D-pad Left state (get/set).    |
| `right_pressed`  | `bool` | D-pad Right state (get/set).   |

### `ui` (UI)

| Method           | Signature                                                            | Description                          |
| ---------------- | -------------------------------------------------------------------- | ------------------------------------ |
| `draw_text`      | `draw_text(x: INT, y: INT, msg: &str)`                               | Draws text at the given coordinates. |
| `draw_rect`      | `draw_rect(x: INT, y: INT, w: INT, h: INT, border: INT, color: INT)` | Draws a rectangle with a border.     |
| `draw_fill_rect` | `draw_fill_rect(x: INT, y: INT, w: INT, h: INT, color: INT)`         | Draws a filled rectangle.            |

### Hooks

The script engine invokes two hooks each frame. Scripts can define these functions to receive callbacks:

| Hook Name        | When Called                                   |
| ---------------- | --------------------------------------------- |
| `on_frame_start` | At the start of each frame, before rendering. |
| `on_frame_end`   | At the end of each frame, after rendering.    |

### Example of script

```rhai
fn on_frame_start() {
    // Read CPU registers
    let a = nes.cpu.a;
    let x = nes.cpu.x;
    let y = nes.cpu.y;

    // Draw register values on screen
    ui.draw_text(0, 0, `A=${a} X=${x} Y=${y}`);

    // Read value from RAM
    let value = nes.ram[0x0057];
    ui.draw_text(0, 10, `value=${value}`);

    // Check controller input
    if nes.ctrl1.a_pressed {
        print("A pressed");
    }

    // Draw a filled rectangle (green bar)
    ui.draw_fill_rect(0, 20, 100, 8, 0x00FF00FF);

    // Draw a bordered rectangle
    ui.draw_rect(0, 30, 64, 32, 1, 0xFFFFFFFF);

    // Access frame counter
    let frame = nes.current_frame();
    ui.draw_text(0, 40, `frame=${frame}`);

    return;
}
```

The architecture is described at [ARCHITECTURE.md](./ARCHITECTURE.md).

## Legal disclaimer

Rustines is a standalone software emulator used exclusively to play legally acquired homebrew games or personal backups of legally owned classic NES cartridges.

This software is not affiliated with, endorsed by, authorized by, or associated in any way with Nintendo Co., Ltd.

NO GAMES ARE INCLUDED. Users must provide their own game ROMs (.nes files). Downloading, sharing, or distributing copyrighted ROMs of games you do not own is strictly prohibited by law. By using this app, you agree that you are solely responsible for ensuring your use complies with local and federal copyright laws in your jurisdiction.
