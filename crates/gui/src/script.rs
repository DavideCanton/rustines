use rustines_core::{System, arch::system::Output};

pub trait ScriptEngine {
    fn reload_script(&mut self) -> Result<(), String>;

    fn invoke_on_frame_start(
        &mut self,
        system: &mut System,
        output: &mut Output,
    ) -> Result<(), String>;

    fn invoke_on_frame_end(
        &mut self,
        system: &mut System,
        output: &mut Output,
    ) -> Result<(), String>;
}

pub struct NoScriptEngine;

impl ScriptEngine for NoScriptEngine {
    fn reload_script(&mut self) -> Result<(), String> {
        Ok(())
    }

    fn invoke_on_frame_start(
        &mut self,
        _system: &mut System,
        _output: &mut Output,
    ) -> Result<(), String> {
        Ok(())
    }

    fn invoke_on_frame_end(
        &mut self,
        _system: &mut System,
        _output: &mut Output,
    ) -> Result<(), String> {
        Ok(())
    }
}

pub type ScriptEngineBox = Box<dyn ScriptEngine>;
