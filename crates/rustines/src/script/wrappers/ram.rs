use rhai::{Engine, INT};
use rustines_core::NesRam;

#[derive(Clone)]
pub struct RamWrapper {
    nes_ram: *mut NesRam,
}

impl RamWrapper {
    pub fn new(ram: &mut NesRam) -> Self {
        Self {
            nes_ram: ram as *mut NesRam,
        }
    }

    pub fn register(engine: &mut Engine) {
        engine
            .register_type::<Self>()
            .register_indexer_get_set(Self::get_ram, Self::set_ram);
    }

    pub fn get_ram(&mut self, address: INT) -> INT {
        self.ram()[address as usize] as INT
    }

    pub fn set_ram(&mut self, address: INT, value: INT) {
        self.ram()[address as usize] = value as u8;
    }

    fn ram(&mut self) -> &mut NesRam {
        unsafe { &mut *self.nes_ram }
    }
}
