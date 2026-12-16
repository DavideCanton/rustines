use rhai::{Engine, INT};
use rustines_core::System;

#[derive(Clone)]
pub struct VRamWrapper {
    system: *mut System,
}

impl VRamWrapper {
    pub fn new(system: &mut System) -> Self {
        Self {
            system: system as *mut System,
        }
    }

    pub fn register(engine: &mut Engine) {
        engine
            .register_type::<Self>()
            .register_indexer_get_set(Self::get_vram, Self::set_vram);
    }

    pub fn get_vram(&mut self, address: INT) -> INT {
        let sys = self.get_system();
        sys.ppu().vram_read(address as u16, sys.mapper()) as INT
    }

    pub fn set_vram(&mut self, address: INT, value: INT) {
        self.get_system()
            .ppu_vram_write(address as u16, value as u8);
    }

    fn get_system(&mut self) -> &mut System {
        unsafe { &mut *self.system }
    }
}
