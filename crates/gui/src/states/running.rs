use std::{collections::HashSet, fs::File, io, sync::Arc};

use gilrs::{EventType, Gilrs};
use log::{error, info, warn};
use rustines_core::{self as core, debug_utils::debug_dump_nametables, render::RenderingLayer};
use winit::{
    event::{ElementState, MouseButton, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow},
    keyboard::KeyCode,
    window::{Window, WindowId},
};
use winit_input_helper::WinitInputHelper;

use crate::{
    AppEventLoopProxy, CustomEvents, FontFactory, Platform, ScriptEngine,
    app_structs::{AutoABState, SpeedupState},
    constants::{self as C, INNER_SIZE},
    fps_counter::FpsCounter,
    input::InputMap,
    pattern_window::PatternTableWindow,
    save_game::{load_save_state, save_game, save_state},
    script::{EngineContext, ScriptEngineBox},
    states::{State, state::PlatformBox},
    types::KeyMap,
};
use web_time::{Duration, Instant};

pub struct RunningState {
    pub(crate) nes_rom: core::NesRom,

    pub(crate) system: core::System,

    pub(crate) render_counter: FpsCounter,
    pub(crate) update_counter: FpsCounter,
    pub(crate) log_point: u32,

    pub(crate) input_map: InputMap,

    pub(crate) pattern_window: PatternTableWindow,

    pub(crate) main_window: Arc<Window>,
    pub(crate) main_window_helper: WinitInputHelper,

    pub(crate) cursor_position: Option<(f64, f64)>,
    pub(crate) zapper_trigger_pressed: bool,
    pub(crate) zapper_needs_update: bool,
    pub(crate) enable_debug_keys: bool,

    pub(crate) pause: bool,
    pub(crate) frame_duration: Duration,
    pub(crate) speedup: SpeedupState,
    pub(crate) auto_ab: AutoABState,
    pub(crate) last_frame_time: Instant,
    pub(crate) accumulator: Duration,
    pub(crate) last_save: u64,
    pub(crate) proxy: AppEventLoopProxy,

    pub(crate) gilrs: Option<Gilrs>,
    pub(crate) platform: PlatformBox,
    pub(crate) output: core::Output,

    pub(crate) continuous_dump_nt: bool,
    pub(crate) script_engine: ScriptEngineBox,
    pub(crate) font_factory: FontFactory,
}

impl RunningState {
    pub fn new(
        nes_rom: core::NesRom,
        system: core::System,
        input_map: InputMap,
        main_window: Arc<Window>,
        enable_debug_keys: bool,
        proxy: AppEventLoopProxy,
        platform: PlatformBox,
        gilrs: Option<Gilrs>,
        output: core::Output,
        script_engine: ScriptEngineBox,
    ) -> Self {
        Self {
            nes_rom,
            render_counter: FpsCounter::new(),
            update_counter: FpsCounter::new(),
            system,
            input_map,
            log_point: 1,
            pattern_window: PatternTableWindow::new(),
            main_window,
            pause: false,
            main_window_helper: WinitInputHelper::new(),
            cursor_position: None,
            zapper_trigger_pressed: false,
            zapper_needs_update: false,
            frame_duration: Duration::from_nanos(1_000_000_000 / C::TARGET_FPS),
            speedup: SpeedupState::default(),
            auto_ab: AutoABState::new(C::AUTO_AB_TICK_INTERVAL),
            enable_debug_keys,
            accumulator: Duration::ZERO,
            last_frame_time: Instant::now(),
            last_save: 0,
            proxy,
            platform,
            gilrs,
            output,
            continuous_dump_nt: false,
            script_engine,
            font_factory: FontFactory::new(),
        }
    }
    pub fn main_window(&self) -> &Window {
        &self.main_window
    }

    pub fn pause(&mut self) {
        self.pause = true;
        self.accumulator = Duration::ZERO;
    }

    pub fn resume(&mut self) {
        self.pause = false;
        self.last_frame_time = Instant::now();
    }

    pub fn platform(&self) -> &dyn Platform {
        self.platform.as_ref()
    }

    fn save_game(&mut self) {
        save_game(
            &self.nes_rom,
            self.system.mapper(),
            self.platform.as_ref(),
            &self.proxy,
        );
    }

    fn script_callback(
        &mut self,
        cb: impl FnOnce(&mut dyn ScriptEngine, EngineContext) -> Result<(), String>,
    ) -> Result<(), String> {
        let ctx = EngineContext {
            font_factory: &mut self.font_factory,
            output: &mut self.output,
            system: &mut self.system,
        };
        cb(self.script_engine.as_mut(), ctx)
    }

    fn update_logic(&mut self) {
        if !self.pause {
            let frame_to_run = if self.speedup.active {
                C::FRAMES_MULTIPLIER_SPEEDUP
            } else {
                1
            };
            for _ in 0..frame_to_run {
                let _ = self.script_callback(|engine, ctx| engine.invoke_on_frame_start(ctx));

                self.update_counter.update();
                while !self.system.ppu().frame_ready() {
                    self.system.tick(&mut self.output);
                    self.auto_ab.process_tick(self.system.controller1_mut());
                }

                let _ = self.script_callback(|engine, ctx| engine.invoke_on_frame_end(ctx));

                // save if enough frames have passed
                let current_frame = self.system.ppu().current_frame();
                if current_frame != self.last_save
                    && current_frame.is_multiple_of(C::TARGET_FPS * C::SAVE_INTERVAL)
                {
                    self.save_game();
                    self.last_save = current_frame;
                }

                if current_frame.is_multiple_of(C::TARGET_FPS * C::SCRIPT_POLL) {
                    let _ = self.script_engine.reload_script();
                }

                if self.continuous_dump_nt && current_frame.is_multiple_of(C::TARGET_FPS) {
                    File::create("nametables.txt")
                        .map(|f| debug_dump_nametables(&self.system, f))
                        .unwrap_or(());
                }
                self.system.ppu_mut().clear_frame_ready();
            }
        }
    }

    fn handle_inputs(&mut self, event_loop: &ActiveEventLoop) {
        self.main_window_helper.end_step();

        let esc_pressed = self.platform.esc_pressed_enabled()
            && self.main_window_helper.key_pressed(KeyCode::Escape);

        if esc_pressed || self.main_window_helper.close_requested() {
            self.save_game();
            if self.platform.should_exit() {
                event_loop.exit();
            }
        } else {
            self.handle_special_keys(event_loop);

            handle_input_keys(
                &self.main_window_helper,
                self.system.controller1_mut(),
                self.input_map.key_map_1(),
            );
            if let Some(ctrl2) = self.system.controller2_mut() {
                handle_input_keys(&self.main_window_helper, ctrl2, self.input_map.key_map_2());
            }

            if self.system.zapper_mut().is_some() && self.zapper_needs_update {
                self.update_zapper_input();
            }
        }

        self.pattern_window.update();
    }

    fn handle_gamepad(&mut self) {
        if let Some(gilrs) = self.gilrs.as_mut() {
            let mut released = HashSet::new();
            let mut pressed = HashSet::new();
            let map = self.input_map.gamepad_map_1();

            while let Some(ev) = gilrs.next_event() {
                match ev.event {
                    EventType::ButtonPressed(b, _) => {
                        if let Some(v) = map.get(&b) {
                            pressed.insert(*v);
                        }
                    }
                    EventType::ButtonReleased(b, _) => {
                        if let Some(v) = map.get(&b) {
                            released.insert(*v);
                        }
                    }
                    // TODO: Handle axis events for analog sticks
                    _ => {}
                }
            }

            let ctrl = self.system.controller1_mut();
            for r in released.difference(&pressed) {
                ctrl.released(*r);
            }
            for p in pressed {
                ctrl.pressed(p);
            }
        }
    }

    pub(crate) fn handle_special_keys(&mut self, event_loop: &ActiveEventLoop) {
        // keep this enabled even when debug keys are disabled
        self.speedup
            .update(self.main_window_helper.key_held(KeyCode::Backquote));

        if self.enable_debug_keys {
            self.handle_debug_keys(event_loop);
        }

        if self.main_window_helper.key_pressed(KeyCode::F5) {
            save_state(&self.nes_rom, &self.system, &self.proxy, self.platform());
        }
        if self.main_window_helper.key_pressed(KeyCode::F9) {
            load_save_state(&self.nes_rom, &self.proxy, self.platform());
        }

        if self.main_window_helper.held_shift() {
            if self.main_window_helper.key_pressed(KeyCode::F12) {
                self.auto_ab.toggle();
                self.display_enabled_message("auto A/B mode", self.auto_ab.active);
            }

            if self.main_window_helper.key_pressed(KeyCode::Digit1) {
                let enabled = self.system.apu_mut().mixer_mut().pulse1().toggle();
                self.display_enabled_message("pulse 1", enabled);
            }
            if self.main_window_helper.key_pressed(KeyCode::Digit2) {
                let enabled = self.system.apu_mut().mixer_mut().pulse2().toggle();
                self.display_enabled_message("pulse 2", enabled);
            }
            if self.main_window_helper.key_pressed(KeyCode::Digit3) {
                let enabled = self.system.apu_mut().mixer_mut().triangle().toggle();
                self.display_enabled_message("triangle", enabled);
            }
            if self.main_window_helper.key_pressed(KeyCode::Digit4) {
                let enabled = self.system.apu_mut().mixer_mut().noise().toggle();
                self.display_enabled_message("noise", enabled);
            }
            if self.main_window_helper.key_pressed(KeyCode::Digit5) {
                let enabled = self.system.apu_mut().mixer_mut().dmc().toggle();
                self.display_enabled_message("dmc", enabled);
            }
            if self.main_window_helper.key_pressed(KeyCode::Digit0) {
                let enabled = self.system.apu_mut().mixer_mut().toggle_all();
                self.display_enabled_message("all audio channels", enabled);
            }

            if self.main_window_helper.key_pressed(KeyCode::Digit6) {
                let enabled = self.system.ppu_mut().toggle_sprite_render();
                self.display_enabled_message("sprite rendering", enabled);
            }
            if self.main_window_helper.key_pressed(KeyCode::Digit7) {
                let enabled = self.system.ppu_mut().toggle_background_render();
                self.display_enabled_message("background rendering", enabled);
            }

            if self.main_window_helper.key_pressed(KeyCode::KeyR) {
                self.system.reset();
                self.display_message("Resetting");
            }
        }
    }

    fn display_enabled_message(&mut self, name: &str, flag: bool) {
        self.display_message(&format!(
            "{} {}",
            if flag { "Enabled" } else { "Disabled" },
            name,
        ));
    }

    fn display_message(&mut self, msg: &str) {
        self.output
            .render_queue_mut()
            .clear_layer(RenderingLayer::StatusText);

        let text = self.font_factory.create_text(
            msg,
            C::MESSAGE_FONT_SIZE,
            C::STATUS_TEXT_LOCATION,
            INNER_SIZE.width as usize,
            INNER_SIZE.height as usize,
        );

        if let Some(text) = text {
            self.output.render_queue_mut().enqueue(
                RenderingLayer::StatusText,
                text,
                C::MESSAGE_SECONDS * C::TARGET_FPS,
            );
        }
    }

    fn handle_debug_keys(&mut self, event_loop: &ActiveEventLoop) {
        if self.main_window_helper.held_shift() {
            if self.main_window_helper.key_pressed(KeyCode::KeyX) {
                if self.pause {
                    self.resume();
                    self.display_message("Resumed");
                } else {
                    self.pause();
                    self.display_message("Paused");
                }
            }

            if self.main_window_helper.key_pressed(KeyCode::KeyD) {
                core::debug_utils::debug_dump_nametables(&self.system, io::stdout());
                core::debug_utils::debug_dump_attribute_tables(&self.system);
                self.display_message("Dumped NT + AT");
            }

            if self.main_window_helper.key_pressed(KeyCode::KeyP) {
                core::debug_utils::debug_dump_palette(&self.system);
                self.display_message("Dumped palette");
            }

            if self.main_window_helper.key_pressed(KeyCode::KeyO) {
                core::debug_utils::debug_dump_oam(self.system.ppu());
                self.display_message("Dumped OAM");
            }

            if self.main_window_helper.key_pressed(KeyCode::KeyQ) {
                core::debug_utils::debug_dump_state(&self.system);
                self.display_message("Dumped state");
            }

            if self.main_window_helper.key_pressed(KeyCode::KeyF) {
                let mut file = File::create("frame.ppm").expect("cannot create file");
                self.output
                    .video()
                    .dump_frame(&mut file)
                    .expect("cannot dump frame");
                self.display_message("Wrote frame to file");
            }

            if self.main_window_helper.key_pressed(KeyCode::KeyT) {
                let log_point = self.log_point;
                println!("LOG_POINT {}", log_point);
                info!("LOG_POINT {}", log_point);

                self.log_point += 1;

                self.system.enable_tracing(true);

                self.display_message("Set logpoint");
            }

            if self.main_window_helper.key_pressed(KeyCode::KeyS) {
                self.pattern_window
                    .show(self.system.mapper(), event_loop, 4);

                self.display_message("Displayed pattern window");
            }

            if self.main_window_helper.key_pressed(KeyCode::KeyM) {
                self.continuous_dump_nt = !self.continuous_dump_nt;
                self.display_enabled_message("nametable dump", self.continuous_dump_nt);
            }
        }
    }

    fn update_zapper_input(&mut self) {
        let size = self.main_window.inner_size();

        let position = if size.width > 0 && size.height > 0 {
            self.cursor_position.map(|(x, y)| {
                let w_ratio = (C::INNER_SIZE.width as f64) / (size.width as f64);
                let h_ratio = (C::INNER_SIZE.height as f64) / (size.height as f64);

                let new_x = (x * w_ratio) as usize;
                let new_y = (y * h_ratio) as usize;

                (new_x, new_y)
            })
        } else {
            None
        };

        self.system
            .set_zapper_input(position, self.zapper_trigger_pressed);
    }
}

impl State for RunningState {
    fn new_events(mut self: Box<Self>, _: &ActiveEventLoop) -> Box<dyn State> {
        self.main_window_helper.step();
        self.pattern_window.step();
        self
    }

    fn window_event(
        mut self: Box<Self>,
        _event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) -> Box<dyn State> {
        if window_id == self.main_window.id() {
            if self.system.zapper_mut().is_some() {
                match &event {
                    WindowEvent::CursorMoved { position, .. } => {
                        self.cursor_position = Some((position.x, position.y));
                        self.zapper_needs_update = true;
                    }
                    WindowEvent::CursorLeft { .. } => {
                        self.cursor_position = None;
                        self.zapper_needs_update = true;
                    }
                    WindowEvent::MouseInput {
                        state,
                        button: MouseButton::Left,
                        ..
                    } => {
                        self.zapper_trigger_pressed = *state == ElementState::Pressed;
                        self.zapper_needs_update = true;
                    }
                    _ => {}
                }
            }

            if self.main_window_helper.process_window_event(&event) {
                // check how much time has passed since last frame
                let now = Instant::now();
                let dt = now.duration_since(self.last_frame_time);
                self.last_frame_time = now;
                self.accumulator += dt;

                // Draw the current frame
                self.output.render();

                self.render_counter.update();
                self.platform.set_title(
                    self.main_window(),
                    &self.nes_rom.rom_name,
                    self.render_counter.current_fps(),
                    self.update_counter.current_fps(),
                );
            }
        } else if self.pattern_window.owns_window_event(window_id) {
            self.pattern_window.window_event(&event);
        }

        self
    }

    fn user_event(
        mut self: Box<Self>,
        _event_loop: &ActiveEventLoop,
        event: CustomEvents,
    ) -> Box<dyn State> {
        match event {
            CustomEvents::Pause => {
                self.pause();
                self.save_game();
            }
            CustomEvents::Resume => {
                self.resume();
            }
            CustomEvents::SaveGameRead(content) => match content
                .ok_or_else(|| "Load save failed".to_string())
                .and_then(|content| {
                    zstd::decode_all(content.as_slice())
                        .map_err(|e| format!("Load save decompress failed: {e})"))
                }) {
                Ok(decoded) => {
                    info!("Read save file");
                    self.system.mapper_mut().set_prg_ram(&decoded);
                }
                Err(e) => {
                    self.display_message("Load save failed");
                    error!("Load save failed: {e:?}");
                }
            },
            CustomEvents::SaveStateRead(content) => {
                match content
                    .ok_or_else(|| "Load state failed".to_string())
                    .and_then(|content| {
                        zstd::decode_all(content.as_slice())
                            .map_err(|e| format!("Load state decompress failed: {e})"))
                    })
                    .and_then(|decoded| {
                        rmp_serde::from_slice::<core::System>(&decoded)
                            .map_err(|e| format!("Load state deserialize failed: {e})"))
                    }) {
                    Ok(system) => {
                        self.system = system;
                        self.display_message("Loaded state");
                        info!("Loaded state");
                    }
                    Err(e) => {
                        self.display_message("Load state failed");
                        error!("Load state failed: {e:?}");
                    }
                }
            }

            CustomEvents::SaveStateWritten(..) => {
                self.display_message("Saved state");
                info!("Saved state");
            }
            CustomEvents::SaveGameWritten(..) => {
                info!("Wrote save file");
            }
            CustomEvents::ConfigWritten(..) => info!("Saved config"),
            _ => {
                warn!("Unexpected event during runtime: {:?}", event);
            }
        }
        self
    }

    fn about_to_wait(mut self: Box<Self>, event_loop: &ActiveEventLoop) -> Box<dyn State> {
        self.handle_inputs(event_loop);
        self.handle_gamepad();

        // run as many updates as possible in the delta that has passed
        while self.accumulator >= self.frame_duration {
            self.update_logic();
            self.accumulator -= self.frame_duration;
        }

        // request redraw for next
        self.main_window.request_redraw();
        self.pattern_window.render();

        event_loop.set_control_flow(ControlFlow::Poll);

        self
    }

    fn resumed(self: Box<Self>, _event_loop: &ActiveEventLoop) -> Box<dyn State> {
        self
    }
}

fn handle_input_keys(input: &WinitInputHelper, ctrl: &mut core::NesController, key_map: &KeyMap) {
    for (k, v) in key_map.iter() {
        if input.key_pressed(*k) || input.key_held(*k) {
            ctrl.pressed(*v);
        }
        if input.key_released(*k) {
            ctrl.released(*v);
        }
    }
}
