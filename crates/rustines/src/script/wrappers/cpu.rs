use rhai::{Engine, INT};
use rustines_core::Cpu;

#[derive(Clone)]
pub struct CpuWrapper {
    cpu: *mut Cpu,
}

impl CpuWrapper {
    pub fn new(cpu: &mut Cpu) -> Self {
        Self {
            cpu: cpu as *mut Cpu,
        }
    }

    pub fn register(engine: &mut Engine) {
        engine
            .register_type::<Self>()
            .register_get_set("a", Self::get_a, Self::set_a)
            .register_get_set("x", Self::get_x, Self::set_x)
            .register_get_set("y", Self::get_y, Self::set_y)
            .register_get_set("p", Self::get_p, Self::set_p)
            .register_get_set("pc", Self::get_pc, Self::set_pc)
            .register_get_set("sp", Self::get_sp, Self::set_sp);
    }

    pub fn get_a(&mut self) -> INT {
        self.cpu().registers().a_reg as INT
    }

    pub fn set_a(&mut self, val: INT) {
        self.cpu().registers_mut().a_reg = val as u8;
    }

    pub fn get_x(&mut self) -> INT {
        self.cpu().registers().x_reg as INT
    }

    pub fn set_x(&mut self, val: INT) {
        self.cpu().registers_mut().x_reg = val as u8;
    }

    pub fn get_y(&mut self) -> INT {
        self.cpu().registers().y_reg as INT
    }

    pub fn set_y(&mut self, val: INT) {
        self.cpu().registers_mut().y_reg = val as u8;
    }

    pub fn get_p(&mut self) -> INT {
        self.cpu().registers().get_p() as INT
    }

    pub fn set_p(&mut self, val: INT) {
        self.cpu().registers_mut().set_p(val as u8);
    }

    pub fn get_pc(&mut self) -> INT {
        self.cpu().registers().pc as INT
    }

    pub fn set_pc(&mut self, val: INT) {
        self.cpu().registers_mut().pc = val as u16;
    }

    pub fn get_sp(&mut self) -> INT {
        self.cpu().registers().sp as INT
    }

    pub fn set_sp(&mut self, val: INT) {
        self.cpu().registers_mut().sp = val as u8;
    }

    fn cpu(&mut self) -> &mut Cpu {
        unsafe { &mut *self.cpu }
    }
}
