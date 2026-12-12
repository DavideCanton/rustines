use pixels::Pixels;
use rustines_core::{MessageLocation, VideoOutput, render::video::MessageHandle};
use rustines_gui::PixelsVideoOutput;
use std::{fs::File, io};

pub struct WasmVideoOutput {
    inner_video: PixelsVideoOutput,
    cache_color: Vec<u8>,
}

impl WasmVideoOutput {
    pub fn new(pixels: Pixels<'static>, width: usize, height: usize) -> Self {
        Self {
            inner_video: PixelsVideoOutput::new(pixels, width, height),
            // cache color correction
            cache_color: (0u8..=255)
                .into_iter()
                .map(|c| ((c as f32 / 255.0).powf(1.0 / 2.2) * 255.0) as u8)
                .collect(),
        }
    }

    #[inline(always)]
    fn fix_color(&mut self, c: u8) -> u8 {
        self.cache_color[c as usize]
    }
}

impl VideoOutput for WasmVideoOutput {
    #[inline(always)]
    fn render_pixel(&mut self, x: usize, y: usize, rgba: u32) {
        // apply color correction since colors on canvas are not rendered linearly
        let [r, g, b, a] = rgba.to_be_bytes();
        let rgba = u32::from_be_bytes([self.fix_color(r), self.fix_color(g), self.fix_color(b), a]);
        self.inner_video.render_pixel(x, y, rgba)
    }

    fn draw(&mut self) {
        self.inner_video.draw()
    }

    fn dump_frame(&self, _file: &mut File) -> io::Result<()> {
        // don't implement this for web
        Ok(())
    }

    fn display_message(
        &mut self,
        message: &str,
        seconds: Option<u64>,
        font_size: f32,
        location: MessageLocation,
        handle: MessageHandle,
    ) {
        self.inner_video
            .display_message(message, seconds, font_size, location, handle);
    }

    fn hide_message(&mut self, id: MessageHandle) {
        self.inner_video.hide_message(id);
    }
}
