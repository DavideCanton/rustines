use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use enum_iterator::all;
use log::info;
use rhai::{AST, Engine, Scope};
use rustines_gui::{EngineContext, ScriptEngine, ScriptEngineHook};

use crate::script::wrappers::{
    ControllerWrapper, CpuWrapper, RamWrapper, SystemWrapper, UIWrapper, VRamWrapper,
};

pub struct RhaiScriptEngine {
    engine: Engine,
    script_ast: Option<AST>,
    script_path: PathBuf,
    last_update_date: Option<u64>,
    hook_map: HashMap<ScriptEngineHook, bool>,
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
            hook_map: HashMap::new(),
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

                for hook in all::<ScriptEngineHook>() {
                    let name = hook.hook_name();
                    self.hook_map
                        .insert(hook, ast.iter_functions().any(|f| f.name == name));
                }

                self.script_ast = Some(ast);
                self.last_update_date = Some(date);

                info!("Loaded script {:?}", self.script_path);
            }
        } else {
            self.script_ast = None;
            self.hook_map.clear();
        }
        Ok(())
    }

    fn has_hook(&self, hook: ScriptEngineHook) -> bool {
        self.hook_map.get(&hook).copied().unwrap_or(false)
    }

    fn invoke_hook(&mut self, hook: ScriptEngineHook, ctx: EngineContext) -> Result<(), String> {
        let has_fn = self.has_hook(hook);

        if has_fn {
            let mut scope = Scope::new();
            scope.push_constant("nes", SystemWrapper::new(ctx.system));
            scope.push_constant("ui", UIWrapper::new(ctx.output, ctx.font_factory));

            let hook_name = hook.hook_name();
            let res = self.engine.call_fn::<()>(
                &mut scope,
                self.script_ast.as_ref().unwrap(),
                hook_name,
                (),
            );
            if let Err(e) = res.as_ref() {
                log::warn!("Script invocation {hook_name} failed: {e:?}");
            }
            res.map_err(|e| e.to_string())
        } else {
            Ok(())
        }
    }
}

fn last_update_date(path: &Path) -> io::Result<u64> {
    Ok(fs::metadata(path)?
        .modified()?
        .duration_since(UNIX_EPOCH)
        .expect("Invalid timestamp")
        .as_secs())
}
