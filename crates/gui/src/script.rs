use enum_iterator::Sequence;
use rustines_core::{Output, System};

use crate::FontFactory;

pub struct EngineContext<'a> {
    pub system: &'a mut System,
    pub output: &'a mut Output,
    pub font_factory: &'a mut FontFactory,
}

#[derive(Hash, Clone, Copy, PartialEq, Eq, Debug, Sequence)]
pub enum ScriptEngineHook {
    FrameStart,
    FrameEnd,
}

impl ScriptEngineHook {
    pub fn hook_name(&self) -> &'static str {
        match self {
            ScriptEngineHook::FrameStart => "on_frame_start",
            ScriptEngineHook::FrameEnd => "on_frame_end",
        }
    }
}

pub trait ScriptEngine {
    fn reload_script(&mut self) -> Result<(), String>;
    fn has_hook(&self, hook: ScriptEngineHook) -> bool;
    fn invoke_hook(&mut self, hook: ScriptEngineHook, ctx: EngineContext) -> Result<(), String>;
}

pub struct NoScriptEngine;

impl ScriptEngine for NoScriptEngine {
    fn reload_script(&mut self) -> Result<(), String> {
        Ok(())
    }

    fn has_hook(&self, _hook: ScriptEngineHook) -> bool {
        false
    }

    fn invoke_hook(&mut self, _hook: ScriptEngineHook, _ctx: EngineContext) -> Result<(), String> {
        Ok(())
    }
}

pub type ScriptEngineBox = Box<dyn ScriptEngine>;
