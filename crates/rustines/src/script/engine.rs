use std::{
    fs, io,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use rhai::{AST, Engine, Scope};
use rustines_gui::{EngineContext, ScriptEngine};

use crate::script::wrappers::{
    ControllerWrapper, CpuWrapper, RamWrapper, SystemWrapper, UIWrapper, VRamWrapper,
};

pub struct RhaiScriptEngine {
    engine: Engine,
    script_ast: Option<AST>,
    script_path: PathBuf,
    last_update_date: Option<u64>,
}

impl RhaiScriptEngine {
    pub fn new(script_path: &Path) -> Self {
        let mut engine = Engine::new();

        SystemWrapper::register(&mut engine);
        CpuWrapper::register(&mut engine);
        RamWrapper::register(&mut engine);
        VRamWrapper::register(&mut engine);
        ControllerWrapper::register(&mut engine);
        UIWrapper::register(&mut engine);

        Self {
            engine,
            script_ast: None,
            script_path: script_path.to_path_buf(),
            last_update_date: None,
        }
    }

    fn invoke(&mut self, name: &str, ctx: EngineContext) -> Result<(), String> {
        if let Some(ast) = self.script_ast.as_ref()
            && ast.iter_functions().any(|f| f.name == name)
        {
            let mut scope = Scope::new();
            scope.push_constant("nes", SystemWrapper::new(ctx.system));
            scope.push_constant("ui", UIWrapper::new(ctx.output, ctx.font_factory));

            let res = self.engine.call_fn::<()>(&mut scope, ast, name, ());
            if let Err(e) = res.as_ref() {
                log::warn!("Script invocation {name} failed: {e:?}");
            }
            res.map_err(|e| e.to_string())
        } else {
            Ok(())
        }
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
            self.script_ast = None;
        }
        Ok(())
    }

    fn invoke_on_frame_start(&mut self, ctx: EngineContext) -> Result<(), String> {
        self.invoke("on_frame_start", ctx)
    }

    fn invoke_on_frame_end(&mut self, ctx: EngineContext) -> Result<(), String> {
        self.invoke("on_frame_end", ctx)
    }
}

fn last_update_date(path: &Path) -> io::Result<u64> {
    Ok(fs::metadata(path)?
        .modified()?
        .duration_since(UNIX_EPOCH)
        .expect("Invalid timestamp")
        .as_secs())
}
