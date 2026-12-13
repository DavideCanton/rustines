use std::{
    fs::File,
    io::{self, Write},
};

use pixels::Pixels;
use rustines_core::{arch::utils::generate_ppm, render::VideoOutput};

pub struct PixelsVideoOutput {
    pixels: Pixels<'static>,
    width: usize,
    #[allow(unused)]
    height: usize,
}

impl PixelsVideoOutput {
    pub fn new(pixels: Pixels<'static>, width: usize, height: usize) -> Self {
        Self {
            pixels,
            width,
            height,
        }
    }
}

impl VideoOutput for PixelsVideoOutput {
    #[inline(always)]
    fn render_pixel(&mut self, x: usize, y: usize, rgba: u32) {
        let buf = self.pixels.frame_mut();
        let i = (y * self.width + x) * 4;
        buf[i..i + 4].copy_from_slice(&rgba.to_be_bytes());
    }

    fn draw(&mut self) {
        self.pixels.render().unwrap();
    }

    fn dump_frame(&self, file: &mut File) -> io::Result<()> {
        let buf = self.pixels.frame();
        let data = generate_ppm(256, 240, buf, true);
        file.write_all(&data)?;
        Ok(())
    }
}
