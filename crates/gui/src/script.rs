use rustines_core::{Output, System};

use crate::FontFactory;

pub struct EngineContext<'a> {
    pub system: &'a mut System,
    pub output: &'a mut Output,
    pub font_factory: &'a mut FontFactory,
}

pub trait ScriptEngine {
    fn reload_script(&mut self) -> Result<(), String>;

    fn invoke_on_frame_start<'a>(&mut self, context: EngineContext<'a>) -> Result<(), String>;

    fn invoke_on_frame_end<'a>(&mut self, context: EngineContext<'a>) -> Result<(), String>;
}

pub struct NoScriptEngine;

impl ScriptEngine for NoScriptEngine {
    fn reload_script(&mut self) -> Result<(), String> {
        Ok(())
    }

    fn invoke_on_frame_start(&mut self, _context: EngineContext<'_>) -> Result<(), String> {
        Ok(())
    }

    fn invoke_on_frame_end(&mut self, _context: EngineContext<'_>) -> Result<(), String> {
        Ok(())
    }
}

pub type ScriptEngineBox = Box<dyn ScriptEngine>;
