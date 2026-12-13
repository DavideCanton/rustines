use std::{cell::RefCell, path::PathBuf, rc::Rc, sync::Arc};

use gilrs::Gilrs;
use log::{error, info, warn};
use rustines_core::{self as core, arch::system::Output, render::VideoOutputBox};
use winit::{
    dpi::PhysicalSize,
    event::WindowEvent,
    event_loop::ActiveEventLoop,
    window::{Window, WindowAttributes, WindowId},
};

use crate::{
    AppEventLoopProxy, CpalOutput, CustomEvents,
    app::CONFIG_PATH,
    constants as C,
    input::InputMap,
    platform::{PendingInputMap, PendingVideoOutput},
    save_game::load_save_game,
    script::ScriptEngineBox,
    states::{RunningState, State, state::PlatformBox},
};

pub struct InitializingState {
    nes_rom: core::NesRom,
    mapper: core::MapperBox,
    trace_boot: bool,
    zapper: bool,
    enable_debug_keys: bool,
    script_engine: ScriptEngineBox,
    proxy: AppEventLoopProxy,
    size: PhysicalSize<u32>,
    pending_window: Option<Arc<Window>>,
    pending_video: PendingVideoOutput,
    pending_input_map: PendingInputMap,
    platform: PlatformBox,
    gilrs: Option<Gilrs>,
}

impl InitializingState {
    pub fn new(
        nes_rom: core::NesRom,
        mapper: core::MapperBox,
        trace_boot: bool,
        zapper: bool,
        width: u32,
        platform: PlatformBox,
        enable_debug_keys: bool,
        proxy: AppEventLoopProxy,
        script_engine: ScriptEngineBox,
    ) -> Self {
        Self {
            nes_rom,
            mapper,
            trace_boot,
            zapper,
            platform,
            enable_debug_keys,
            script_engine,
            proxy,
            size: C::width_to_size(width),
            pending_window: None,
            pending_video: Rc::new(RefCell::new(None)),
            pending_input_map: Rc::new(RefCell::new(None)),
            gilrs: Gilrs::new()
                .inspect_err(|e| info!("Cannot initialize gilrs: {e:?}"))
                .ok(),
        }
    }

    fn write_default_config(&mut self) -> InputMap {
        let default = InputMap::default_map();
        let serialized = serde_json::to_string(&default);
        match serialized {
            Ok(text) => {
                self.platform.start_write_text_file(
                    PathBuf::from(CONFIG_PATH),
                    &self.proxy,
                    &text,
                    Box::new(CustomEvents::ConfigWritten),
                );
            }
            Err(e) => warn!("Cannot write default config: {e}"),
        }
        default
    }

    fn init_running(
        self,
        video: VideoOutputBox,
        input_map: InputMap,
        main_window: Arc<Window>,
    ) -> Box<dyn State> {
        let audio: core::AudioOutputBox = match CpalOutput::new() {
            Ok(mut cpal) => {
                cpal.play().expect("Can't play");
                Box::new(cpal)
            }
            Err(e) => {
                warn!("Cannot initialize audio: {}", e);
                Box::new(core::NoAudio)
            }
        };

        load_save_game(
            &self.nes_rom,
            self.mapper.as_ref(),
            self.platform.as_ref(),
            &self.proxy,
        );

        let mut system = core::System::new(self.mapper, self.zapper);

        if self.trace_boot {
            system.enable_tracing(true);
        }

        let new_state = RunningState::new(
            self.nes_rom,
            system,
            input_map,
            main_window,
            self.enable_debug_keys,
            self.proxy,
            self.platform,
            self.gilrs,
            Output::new(video, audio),
            self.script_engine,
        );

        Box::new(new_state)
    }
}

impl State for InitializingState {
    fn resumed(mut self: Box<Self>, event_loop: &ActiveEventLoop) -> Box<dyn State> {
        let main_window = match event_loop.create_window(
            WindowAttributes::default()
                .with_title("Rustines")
                .with_inner_size(self.size)
                .with_min_inner_size(self.size),
        ) {
            Ok(window) => Arc::new(window),
            Err(e) => {
                error!("Failed to create window: {}", e);
                event_loop.exit();
                return self;
            }
        };

        self.platform
            .init_window_hook(Arc::clone(&main_window), self.size);

        self.pending_window = Some(Arc::clone(&main_window));

        self.platform.init_pending_video(
            Arc::clone(&main_window),
            Rc::clone(&self.pending_video),
            self.size,
        );

        self.platform.start_read_text_file(
            PathBuf::from(CONFIG_PATH),
            &self.proxy,
            Box::new(CustomEvents::ConfigRead),
        );

        self
    }

    fn user_event(
        mut self: Box<Self>,
        _event_loop: &ActiveEventLoop,
        event: CustomEvents,
    ) -> Box<dyn State> {
        match event {
            CustomEvents::ConfigWritten(..) => {
                info!("Wrote config");
            }
            CustomEvents::ConfigRead(content) => match content {
                Some(c) => {
                    *self.pending_input_map.borrow_mut() = match serde_json::from_str(&c) {
                        Ok(input_map) => input_map,
                        Err(e) => {
                            warn!("Failed to parse config, defaulting: {e}");
                            // use default, don't overwrite the file, so the user can fix it
                            Some(InputMap::default_map())
                        }
                    }
                }
                None => {
                    let default = self.write_default_config();
                    *self.pending_input_map.borrow_mut() = Some(default);
                }
            },
            e => {
                warn!("Unexpected event during init: {:?}", e);
            }
        }
        self
    }

    fn about_to_wait(mut self: Box<Self>, _event_loop: &ActiveEventLoop) -> Box<dyn State> {
        if self.pending_video.borrow().is_some() && self.pending_input_map.borrow().is_some() {
            let video = self.pending_video.borrow_mut().take().unwrap();
            let input_map = self.pending_input_map.borrow_mut().take().unwrap();
            let window = self.pending_window.take().unwrap();

            self.init_running(video, input_map, window)
        } else {
            self
        }
    }

    fn new_events(self: Box<Self>, _: &ActiveEventLoop) -> Box<dyn State> {
        self
    }

    fn window_event(
        self: Box<Self>,
        _event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        _event: WindowEvent,
    ) -> Box<dyn State> {
        self
    }
}
