use std::{cell::RefCell, fs, path::PathBuf, rc::Rc, sync::Arc};

use log::info;
use rustines_core::render::VideoOutput;
use rustines_gui::{
    AppEventLoopProxy, PixelsVideoOutput, Platform, ReadEventConstructor, WriteEventConstructor,
    constants::INNER_SIZE, create_pixels,
};
use winit::{dpi::PhysicalSize, window::Window};

pub struct DesktopPlatform;

impl Platform for DesktopPlatform {
    fn set_title(&self, window: &Window, rom_name: &str, render_fps: f64, update_fps: f64) {
        let r_fps = format_fps(render_fps, "FPS");
        let u_fps = format_fps(update_fps, "Simulation FPS");

        let title = format!("{} | {r_fps} | {u_fps}", rom_name);

        window.set_title(&format!("Rustines | {title}"));
    }

    fn init_window_hook(&self, _window: Arc<Window>, _size: PhysicalSize<u32>) {}

    fn init_pending_video(
        &self,
        main_window: Arc<Window>,
        pending_video: Rc<RefCell<Option<Box<dyn VideoOutput>>>>,
        size: PhysicalSize<u32>,
    ) {
        let pixels =
            pollster::block_on(create_pixels(Arc::clone(&main_window), size, None)).unwrap();

        let video = PixelsVideoOutput::new(
            pixels,
            INNER_SIZE.width as usize,
            INNER_SIZE.height as usize,
        );

        *pending_video.borrow_mut() = Some(Box::new(video));
    }

    fn esc_pressed_enabled(&self) -> bool {
        true
    }

    fn start_read_binary_file(
        &self,
        path: PathBuf,
        proxy: &AppEventLoopProxy,
        evt_ctor: ReadEventConstructor<Vec<u8>>,
    ) {
        let ret = if !path.exists() {
            info!("File {path:?} not found");
            None
        } else {
            fs::read(&path)
                .inspect_err(|e| {
                    info!("Cannot read {path:?}: {e}");
                })
                .ok()
        };
        let _ = proxy.send_event(evt_ctor(ret));
    }

    fn start_read_text_file(
        &self,
        path: PathBuf,
        proxy: &AppEventLoopProxy,
        evt_ctor: ReadEventConstructor<String>,
    ) {
        let ret = if !path.exists() {
            info!("File {path:?} not found");
            None
        } else {
            fs::read_to_string(&path)
                .inspect_err(|e| {
                    info!("Cannot read {path:?}: {e}");
                })
                .ok()
        };
        let _ = proxy.send_event(evt_ctor(ret));
    }

    fn start_write_binary_file(
        &self,
        path: PathBuf,
        proxy: &AppEventLoopProxy,
        content: &[u8],
        evt_ctor: WriteEventConstructor,
    ) {
        let res = fs::write(&path, content).inspect_err(|e| {
            info!("Cannot write {path:?}: {e}");
        });
        let _ = proxy.send_event(evt_ctor(path, res.is_ok()));
    }

    fn start_write_text_file(
        &self,
        path: PathBuf,
        proxy: &AppEventLoopProxy,
        content: &str,
        evt_ctor: WriteEventConstructor,
    ) {
        let res = fs::write(&path, content).inspect_err(|e| {
            info!("Cannot write {path:?}: {e}");
        });
        let _ = proxy.send_event(evt_ctor(path, res.is_ok()));
    }

    fn should_exit(&self) -> bool {
        true
    }
}

fn format_fps(fps: f64, msg: &str) -> String {
    format!("{}: {:.1}", msg, fps)
}
