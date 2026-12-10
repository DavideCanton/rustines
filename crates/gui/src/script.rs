#![allow(dead_code)]
use std::path::Path;

use crate::constants as C;
use rhai::{AST, Engine, EvalAltResult, INT, Scope};
use rustines_core::{MessageLocation, System, arch::system::Output, video::MessageHandle};

#[derive(Clone)]
struct SystemWrapper {
    system: *mut System,
    output: *mut Output,
}

impl SystemWrapper {
    pub fn new(system: &mut System, output: &mut Output) -> Self {
        Self {
            system: system as *mut System,
            output: output as *mut Output,
        }
    }

    pub fn get_ram(&mut self, address: INT) -> INT {
        self.get_system().ram()[address as usize] as INT
    }

    pub fn set_ram(&mut self, address: INT, value: INT) {
        self.get_system().ram_mut()[address as usize] = value as u8;
    }

    pub fn get_vram(&mut self, address: INT) -> INT {
        let sys = self.get_system();
        sys.ppu().vram_read(address as u16, sys.mapper()) as INT
    }

    pub fn set_vram(&mut self, address: INT, value: INT) {
        let sys = self.get_system();
        sys.ppu
            .vram_write(address as u16, value as u8, sys.mapper.as_mut());
    }

    pub fn current_frame(&mut self) -> INT {
        self.get_system().ppu().current_frame() as INT
    }

    pub fn draw_text(&mut self, handle: INT, x: INT, y: INT, msg: &str) {
        self.get_output().video_mut().display_message(
            msg,
            None,
            C::MESSAGE_FONT_SIZE,
            MessageLocation::Custom(x as u8, y as u8),
            handle as MessageHandle,
        );
    }

    pub fn hide_text(&mut self, handle: INT) {
        self.get_output().video_mut().hide_message(handle as u64);
    }

    fn get_system(&mut self) -> &mut System {
        unsafe { &mut *self.system }
    }

    fn get_output(&mut self) -> &mut Output {
        unsafe { &mut *self.output }
    }
}

pub struct ScriptEngine {
    engine: Engine,
    script_ast: Option<AST>,
}

impl ScriptEngine {
    pub fn new() -> Self {
        let mut engine = Engine::new();

        engine
            .register_type::<SystemWrapper>()
            .register_fn("get_ram", SystemWrapper::get_ram)
            .register_fn("set_ram", SystemWrapper::set_ram)
            .register_fn("get_vram", SystemWrapper::get_vram)
            .register_fn("set_vram", SystemWrapper::set_vram)
            .register_fn("draw_text", SystemWrapper::draw_text)
            .register_fn("hide_text", SystemWrapper::hide_text)
            .register_get("current_frame", SystemWrapper::current_frame);

        ScriptEngine {
            engine,
            script_ast: None,
        }
    }

    pub fn load_script(&mut self, script: &Path) -> Result<(), Box<EvalAltResult>> {
        let ast = self.engine.compile_file(script.to_path_buf())?;
        self.script_ast = Some(ast);
        Ok(())
    }

    pub fn invoke_on_frame_start(
        &mut self,
        system: &mut System,
        output: &mut Output,
    ) -> Result<(), Box<EvalAltResult>> {
        self.invoke("on_frame_start", system, output)
    }

    pub fn invoke_on_frame_end(
        &mut self,
        system: &mut System,
        output: &mut Output,
    ) -> Result<(), Box<EvalAltResult>> {
        self.invoke("on_frame_end", system, output)
    }

    fn invoke(
        &mut self,
        name: &str,
        system: &mut System,
        output: &mut Output,
    ) -> Result<(), Box<EvalAltResult>> {
        if let Some(ast) = self.script_ast.as_ref()
            && ast.iter_functions().any(|f| f.name == name)
        {
            let mut scope = Scope::new();
            scope.push_constant("nes", SystemWrapper::new(system, output));

            let res = self.engine.call_fn::<()>(&mut scope, ast, name, ());
            if let Err(e) = res.as_ref() {
                log::warn!("Script invocation {name} failed: {e:?}");
            }
            return res;
        }

        Ok(())
    }
}
