use glob::glob;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs, io,
    path::Path,
    time::UNIX_EPOCH,
};

use enum_iterator::all;
use rustines_gui::{EngineContext, ScriptEngine, ScriptEngineHook};

use crate::script::wrappers::{
    ControllerWrapper, CpuWrapper, RamWrapper, SystemWrapper, UIWrapper, VRamWrapper,
};

struct Script {
    ast: rhai::AST,
    last_update_date: u64,
    hook_map: HashMap<ScriptEngineHook, bool>,
}

impl Script {
    fn new(path: &Path, engine: &rhai::Engine) -> Result<Self, String> {
        let path = path.to_path_buf();

        let ast = engine
            .compile_file(path.clone())
            .map_err(|e| e.to_string())?;

        let mut hook_map = HashMap::new();

        for hook in all::<ScriptEngineHook>() {
            let name = hook.hook_name();
            hook_map.insert(hook, ast.iter_functions().any(|f| f.name == name));
        }

        let last_update_date = last_update_date(&path).map_err(|e| e.to_string())?;

        Ok(Self {
            ast,
            hook_map,
            last_update_date,
        })
    }
    fn has_hook(&self, hook: ScriptEngineHook) -> bool {
        self.hook_map.get(&hook).copied().unwrap_or(false)
    }
}

fn last_update_date(path: &Path) -> Result<u64, io::Error> {
    let date = fs::metadata(path)?
        .modified()?
        .duration_since(UNIX_EPOCH)
        .expect("Invalid timestamp")
        .as_secs();
    Ok(date)
}

pub struct RhaiScriptEngine {
    engine: rhai::Engine,
    // use treemap to ensure deterministic script evaluation
    scripts: BTreeMap<String, Script>,
    pattern: String,
}

impl RhaiScriptEngine {
    pub fn new(script_folder: &Path, rom_name: &str) -> Self {
        let mut engine = rhai::Engine::new();

        SystemWrapper::register(&mut engine);
        CpuWrapper::register(&mut engine);
        RamWrapper::register(&mut engine);
        VRamWrapper::register(&mut engine);
        ControllerWrapper::register(&mut engine);
        UIWrapper::register(&mut engine);

        Self {
            engine,
            scripts: BTreeMap::new(),
            pattern: format!("{}/{}/*.rhai", script_folder.display(), rom_name),
        }
    }
}

impl ScriptEngine for RhaiScriptEngine {
    fn reload_script(&mut self) -> Result<(), String> {
        let globbed = glob(&self.pattern);

        if let Err(e) = globbed {
            log::warn!("Failed globbing: {e:?}");
            return Err(e.to_string());
        }

        let mut found = HashSet::new();

        for file_path in globbed.unwrap().flatten() {
            let name = file_path.file_name();
            if name.is_none() {
                continue;
            }

            let key = name.unwrap().to_string_lossy().into_owned();

            let current_date = last_update_date(file_path.as_ref()).unwrap_or(0);

            let needs_reload = match self.scripts.get(&key) {
                Some(existing) => current_date > existing.last_update_date,
                None => true,
            };

            if needs_reload {
                let script = match Script::new(&file_path, &self.engine) {
                    Ok(s) => s,
                    Err(e) => {
                        log::warn!("Failed script compilation: {e:?}");
                        continue;
                    }
                };
                self.scripts.insert(key.clone(), script);
                found.insert(key);
                log::info!("Reloaded script {:?}", file_path);
            } else {
                found.insert(key);
            }
        }

        self.scripts.retain(|k, _| found.contains(k));

        Ok(())
    }

    fn invoke_hook(&mut self, hook: ScriptEngineHook, ctx: EngineContext) {
        let args = callback_args(ctx);

        for script in self.scripts.values() {
            if script.has_hook(hook) {
                let mut scope = rhai::Scope::new();

                let hook_name = hook.hook_name();
                let res =
                    self.engine
                        .call_fn::<()>(&mut scope, &script.ast, hook_name, args.clone());

                if let Err(e) = res.as_ref() {
                    log::warn!("Script invocation {hook_name} failed: {e:?}");
                }
            }
        }
    }

    fn has_hook(&self, hook: ScriptEngineHook) -> bool {
        self.scripts.values().any(|s| s.has_hook(hook))
    }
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
