use std::{
    fs, io,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use log::warn;
use rhai::{AST, Engine, Scope};
use rustines_core::{Output, System};
use rustines_gui::ScriptEngine;

use crate::script::wrappers::{CpuWrapper, RamWrapper, SystemWrapper, UIWrapper, VRamWrapper};

pub struct RhaiScriptEngine {
    engine: Engine,
    script_ast: Option<AST>,
    script_path: PathBuf,
    last_update_date: Option<u64>,
}

impl RhaiScriptEngine {
    pub fn new(script_path: &Path) -> Self {
        let mut engine = Engine::new();

        engine
            .register_type::<SystemWrapper>()
            .register_get("current_frame", SystemWrapper::current_frame)
            .register_get("cpu", |w: &mut SystemWrapper| w.cpu_wrapper.clone())
            .register_get("ram", |w: &mut SystemWrapper| w.ram_wrapper.clone())
            .register_get("vram", |w: &mut SystemWrapper| w.vram_wrapper.clone());

        engine
            .register_type::<CpuWrapper>()
            .register_get_set("a", CpuWrapper::get_a, CpuWrapper::set_a)
            .register_get_set("x", CpuWrapper::get_x, CpuWrapper::set_x)
            .register_get_set("y", CpuWrapper::get_y, CpuWrapper::set_y)
            .register_get_set("p", CpuWrapper::get_p, CpuWrapper::set_p)
            .register_get_set("pc", CpuWrapper::get_pc, CpuWrapper::set_pc)
            .register_get_set("sp", CpuWrapper::get_sp, CpuWrapper::set_sp);

        engine
            .register_type::<RamWrapper>()
            .register_indexer_get_set(RamWrapper::get_ram, RamWrapper::set_ram);

        engine
            .register_type::<VRamWrapper>()
            .register_indexer_get_set(VRamWrapper::get_vram, VRamWrapper::set_vram);

        engine
            .register_type::<UIWrapper>()
            .register_fn("draw_text", UIWrapper::draw_text)
            .register_fn("hide_text", UIWrapper::hide_text);

        Self {
            engine,
            script_ast: None,
            script_path: script_path.to_path_buf(),
            last_update_date: None,
        }
    }

    fn invoke(
        &mut self,
        name: &str,
        system: &mut System,
        output: &mut Output,
    ) -> Result<(), String> {
        if let Some(ast) = self.script_ast.as_ref()
            && ast.iter_functions().any(|f| f.name == name)
        {
            let mut scope = Scope::new();
            scope.push_constant("nes", SystemWrapper::new(system));
            scope.push_constant("ui", UIWrapper::new(output));

            let res = self.engine.call_fn::<()>(&mut scope, ast, name, ());
            if let Err(e) = res.as_ref() {
                log::warn!("Script invocation {name} failed: {e:?}");
            }
            return res.map_err(|e| e.to_string());
        }

        Ok(())
    }
}

impl ScriptEngine for RhaiScriptEngine {
    fn reload_script(&mut self) -> Result<(), String> {
        if let Ok(date) = last_update_date(&self.script_path) {
            if self.last_update_date.map(|d| date > d).unwrap_or(true) {
                let ast = self
                    .engine
                    .compile_file(self.script_path.clone())
                    .map_err(|e| e.to_string())?;

                self.script_ast = Some(ast);
                self.last_update_date = Some(date);
            }
        } else {
            warn!("Cannot read metadata for {:?}", self.script_path);
            self.script_ast = None;
        }
        Ok(())
    }

    fn invoke_on_frame_start(
        &mut self,
        system: &mut System,
        output: &mut Output,
    ) -> Result<(), String> {
        self.invoke("on_frame_start", system, output)
    }

    fn invoke_on_frame_end(
        &mut self,
        system: &mut System,
        output: &mut Output,
    ) -> Result<(), String> {
        self.invoke("on_frame_end", system, output)
    }
}

fn last_update_date(path: &Path) -> io::Result<u64> {
    Ok(fs::metadata(path)?
        .modified()?
        .duration_since(UNIX_EPOCH)
        .expect("Invalid timestamp")
        .as_secs())
}
