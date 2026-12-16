use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use enum_iterator::all;
use log::info;
use rustines_gui::{EngineContext, ScriptEngine, ScriptEngineHook};

use crate::script::wrappers::{
    ControllerWrapper, CpuWrapper, RamWrapper, SystemWrapper, UIWrapper, VRamWrapper,
};

pub struct RhaiScriptEngine {
    engine: rhai::Engine,
    script_ast: Option<rhai::AST>,
    script_path: PathBuf,
    last_update_date: Option<u64>,
    hook_map: HashMap<ScriptEngineHook, bool>,
}

impl RhaiScriptEngine {
    pub fn new(script_path: &Path) -> Self {
        let mut engine = rhai::Engine::new();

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
            let mut scope = rhai::Scope::new();

            let hook_name = hook.hook_name();
            let res = self.engine.call_fn::<()>(
                &mut scope,
                self.script_ast.as_ref().unwrap(),
                hook_name,
                callback_args(ctx),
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

fn callback_args(ctx: EngineContext) -> (SystemWrapper, UIWrapper) {
    let nes = SystemWrapper::new(ctx.system);
    let ui = UIWrapper::new(ctx.output, ctx.font_factory);
    (nes, ui)
}

#[cfg(test)]
mod tests {
    use rustines_core::{Mapper, MirroringType, Output, System, utils::named::Named};
    use rustines_gui::{EngineContext, FontFactory};
    use serde::{Deserialize, Serialize};

    use crate::script::engine::callback_args;

    #[derive(Serialize, Deserialize)]
    struct FakeMapper;

    impl Named for FakeMapper {
        fn name(&self) -> &str {
            "foo"
        }
    }

    #[typetag::serde]
    impl Mapper for FakeMapper {
        fn mirroring_mode(&self) -> MirroringType {
            MirroringType::Vertical
        }

        fn fetch_cpu(&self, _addr: u16) -> u8 {
            todo!()
        }

        fn store_cpu(&mut self, _addr: u16, _val: u8) {
            todo!()
        }

        fn fetch_ppu(&self, _addr: u16) -> u8 {
            0
        }

        fn store_ppu(&mut self, _addr: u16, _val: u8) {
            todo!()
        }
    }

    #[test]
    pub fn test_engine_ctx() {
        let mapper = Box::new(FakeMapper);
        let mut output = Output::empty();

        let ctx = EngineContext {
            font_factory: &mut FontFactory::new(),
            output: &mut output,
            system: &mut System::new(mapper, false),
        };

        let (mut nes, mut ui) = callback_args(ctx);

        assert_eq!(nes.cpu_wrapper.get_a(), 0);
        ui.draw_fill_rect(0, 1, 2, 3, 42);

        assert_eq!(output.render_queue_mut().len(), 1);
    }
}
