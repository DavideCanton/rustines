use std::path::Path;

use crate::constants as C;
use log::info;
use rustines_core as core;

use crate::{
    AppEventLoopProxy, CustomEvents, Platform,
    constants::{SAVE_COMPRESSION_LEVEL, SAVE_GAME_EXTENSION, SAVE_STATE_EXTENSION},
};

pub fn load_save_state(nes_rom: &core::NesRom, proxy: &AppEventLoopProxy, platform: &dyn Platform) {
    if let Some(path) = nes_rom.file_path.as_ref() {
        platform.start_read_binary_file(
            path.with_extension(SAVE_STATE_EXTENSION),
            proxy,
            Box::new(CustomEvents::SaveStateRead),
        );
    }
}

pub fn load_save_game(
    nes_rom: &core::NesRom,
    mapper: &dyn core::Mapper,
    platform: &dyn Platform,
    proxy: &AppEventLoopProxy,
) {
    if let Some((path, _)) = supports_save(nes_rom, mapper) {
        platform.start_read_binary_file(
            path.with_extension(SAVE_GAME_EXTENSION),
            proxy,
            Box::new(CustomEvents::SaveGameRead),
        );
    }
}

pub fn save_state(
    nes_rom: &core::NesRom,
    system: &core::System,
    proxy: &AppEventLoopProxy,
    platform: &dyn Platform,
) {
    if let Some(path) = nes_rom.file_path.as_ref() {
        let bytes = (if C::NAMED_SAVE {
            rmp_serde::to_vec_named(system)
        } else {
            rmp_serde::to_vec(system)
        })
        .expect("Cannot create save state");

        match zstd::encode_all(bytes.as_slice(), SAVE_COMPRESSION_LEVEL) {
            Ok(compressed) => platform.start_write_binary_file(
                path.with_extension(SAVE_STATE_EXTENSION),
                proxy,
                &compressed,
                Box::new(CustomEvents::SaveStateWritten),
            ),
            Err(e) => info!("Compress save state failed: {e}"),
        }
    }
}

fn supports_save<'n, 'm>(
    nes_rom: &'n core::NesRom,
    mapper: &'m dyn core::Mapper,
) -> Option<(&'n Path, &'m [u8])> {
    if !nes_rom.header.battery_backed_prg_ram() {
        return None;
    }

    let path = nes_rom.file_path.as_ref()?;
    let memory = mapper.get_prg_ram()?;

    Some((path, memory))
}

pub fn save_game(
    nes_rom: &core::NesRom,
    mapper: &dyn core::Mapper,
    platform: &dyn Platform,
    proxy: &AppEventLoopProxy,
) {
    if let Some((path, memory)) = supports_save(nes_rom, mapper) {
        info!("Writing save file");

        match zstd::encode_all(memory, SAVE_COMPRESSION_LEVEL) {
            Ok(compressed) => platform.start_write_binary_file(
                path.with_extension(SAVE_GAME_EXTENSION),
                proxy,
                &compressed,
                Box::new(CustomEvents::SaveGameWritten),
            ),
            Err(e) => info!("Compress save state failed: {e}"),
        }
    }
}
