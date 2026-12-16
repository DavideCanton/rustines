use rhai::{Engine, INT};
use rustines_core::{System, arch::system::SystemFields};

use crate::script::wrappers::{ControllerWrapper, CpuWrapper, RamWrapper, VRamWrapper};

#[derive(Clone)]
pub struct SystemWrapper {
    system: *mut System,

    pub cpu_wrapper: CpuWrapper,
    pub ram_wrapper: RamWrapper,
    pub vram_wrapper: VRamWrapper,
    pub ctrl1_wrapper: ControllerWrapper,
    pub ctrl2_wrapper: ControllerWrapper,
}

impl SystemWrapper {
    pub fn new(system: &mut System) -> Self {
        let fields = SystemFields::new(system);

        Self {
            system: fields.system,
            cpu_wrapper: CpuWrapper::new(fields.cpu),
            ram_wrapper: RamWrapper::new(fields.ram),
            vram_wrapper: VRamWrapper::new(fields.system),
            ctrl1_wrapper: ControllerWrapper::new(Some(fields.controller1)),
            ctrl2_wrapper: ControllerWrapper::new(fields.controller2),
        }
    }

    pub fn register(engine: &mut Engine) {
        engine
            .register_type::<Self>()
            .register_get("current_frame", Self::current_frame)
            .register_get("cpu", |w: &mut Self| w.cpu_wrapper.clone())
            .register_get("ram", |w: &mut Self| w.ram_wrapper.clone())
            .register_get("vram", |w: &mut Self| w.vram_wrapper.clone())
            .register_get("ctrl1", |w: &mut Self| w.ctrl1_wrapper.clone())
            .register_get("ctrl2", |w: &mut Self| w.ctrl2_wrapper.clone());
    }

    pub fn current_frame(&mut self) -> INT {
        self.get_system().ppu().current_frame() as INT
    }

    fn get_system(&mut self) -> &mut System {
        unsafe { &mut *self.system }
    }
}
