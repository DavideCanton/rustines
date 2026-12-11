# rustines

An (ambitious) project aimed to develop a NES emulator written in Rust.

Stuff implemented:

- [x] run roms (mappers 0, 1, 2, 3 implemented)
- [x] ppu
- [x] audio
- [x] input handling (~~not the zapper~~ zapper too!)
- [x] wasm support
- [x] scripting engine

The code is poorly documented at the moment.

The emulator has just a simple CLI at the moment.

Uses [pixels](https://docs.rs/pixels/latest/pixels/), [winit](https://docs.rs/winit/latest/winit/) and [cpal](https://docs.rs/cpal/latest/cpal/).

The font used for drawing state messages is [Public Pixel](https://ggbot.itch.io/public-pixel-font).

The emulator supports basic scripts in [Rhai](https://rhai.rs/).

The architecture is described at [ARCHITECTURE.md](./ARCHITECTURE.md).

## Legal disclaimer

Rustines is a standalone software emulator used exclusively to play legally acquired homebrew games or personal backups of legally owned classic NES cartridges.

This software is not affiliated with, endorsed by, authorized by, or associated in any way with Nintendo Co., Ltd.

NO GAMES ARE INCLUDED. Users must provide their own game ROMs (.nes files). Downloading, sharing, or distributing copyrighted ROMs of games you do not own is strictly prohibited by law. By using this app, you agree that you are solely responsible for ensuring your use complies with local and federal copyright laws in your jurisdiction.
