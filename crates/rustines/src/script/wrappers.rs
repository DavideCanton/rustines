use rhai::{Engine, INT};
use rustines_core::{
    NesController, Output, System,
    arch::{controller::NesKey, cpu::Cpu, system::NesRam},
    render::{Border, Drawable, Rect, RenderingLayer},
};
use rustines_gui::{FontFactory, TextLocation, constants as C};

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
        Self {
            system: system as *mut System,
            cpu_wrapper: CpuWrapper::new(system.cpu_mut()),
            ram_wrapper: RamWrapper::new(system.ram_mut()),
            vram_wrapper: VRamWrapper::new(system),
            ctrl1_wrapper: ControllerWrapper::new(Some(system.controller1_mut())),
            ctrl2_wrapper: ControllerWrapper::new(system.controller2_mut()),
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

#[derive(Clone)]
pub struct ControllerWrapper {
    controller: Option<*mut NesController>,
}

impl ControllerWrapper {
    const KEYS: [(&'static str, NesKey); 8] = [
        ("a", NesKey::A),
        ("b", NesKey::B),
        ("select", NesKey::Select),
        ("start", NesKey::Start),
        ("up", NesKey::Up),
        ("down", NesKey::Down),
        ("left", NesKey::Left),
        ("right", NesKey::Right),
    ];

    pub fn new(controller: Option<&mut NesController>) -> Self {
        Self {
            controller: controller.map(|c| c as *mut NesController),
        }
    }

    pub fn register(engine: &mut Engine) {
        engine.register_type::<Self>();

        for (name, key) in Self::KEYS {
            engine.register_get_set(
                format!("{name}_pressed"),
                move |w: &mut Self| w.get_button(key),
                move |w: &mut Self, value| w.set_button(key, value),
            );
        }
    }

    pub fn get_button(&mut self, key: NesKey) -> bool {
        self.get_controller()
            .map(|c| c.buttons()[key as usize])
            .unwrap_or(false)
    }

    pub fn set_button(&mut self, key: NesKey, value: bool) {
        if let Some(c) = self.get_controller() {
            c.set_button(key, value);
        }
    }

    fn get_controller(&mut self) -> Option<&mut NesController> {
        self.controller.map(|c| unsafe { &mut *c })
    }
}

#[derive(Clone)]
pub struct UIWrapper {
    output: *mut Output,
    font_factory: *mut FontFactory,
}

impl UIWrapper {
    pub fn new(output: &mut Output, font_factory: &mut FontFactory) -> Self {
        Self {
            output: output as *mut Output,
            font_factory: font_factory as *mut FontFactory,
        }
    }

    pub fn register(engine: &mut Engine) {
        engine
            .register_type::<Self>()
            .register_fn("draw_text", Self::draw_text)
            .register_fn("draw_rect", Self::draw_rect)
            .register_fn("draw_fill_rect", Self::draw_fill_rect);
    }

    pub fn draw_text(&mut self, x: INT, y: INT, msg: &str) {
        if !msg.is_empty() {
            let text = self.get_font_factory().create_text(
                msg,
                C::MESSAGE_FONT_SIZE,
                TextLocation::Custom(x as usize, y as usize),
                C::INNER_SIZE.width as usize,
                C::INNER_SIZE.height as usize,
            );

            if let Some(text) = text {
                self.enqueue_drawable(text);
            }
        }
    }

    pub fn draw_rect(&mut self, x: INT, y: INT, w: INT, h: INT, b: INT, color: INT) {
        let rect = Rect::new(
            x as usize,
            y as usize,
            w as usize,
            h as usize,
            None,
            Some(Border::new(b as usize, color as u32)),
        );
        self.enqueue_drawable(rect);
    }

    pub fn draw_fill_rect(&mut self, x: INT, y: INT, w: INT, h: INT, f_color: INT) {
        let rect = Rect::new(
            x as usize,
            y as usize,
            w as usize,
            h as usize,
            Some(f_color as u32),
            None,
        );
        self.enqueue_drawable(rect);
    }

    fn enqueue_drawable<D: Drawable + 'static>(&mut self, drawable: D) {
        self.get_output()
            .render_queue_mut()
            .enqueue(RenderingLayer::Script, drawable, 1);
    }

    fn get_output(&mut self) -> &mut Output {
        unsafe { &mut *self.output }
    }

    fn get_font_factory(&mut self) -> &mut FontFactory {
        unsafe { &mut *self.font_factory }
    }
}
