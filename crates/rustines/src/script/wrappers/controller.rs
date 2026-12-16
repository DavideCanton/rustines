use rustines_core::{NesController, NesKey};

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

    pub fn register(engine: &mut rhai::Engine) {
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
