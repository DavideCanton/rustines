use std::{fs::File, io};

pub trait VideoOutput {
    fn render_pixel(&mut self, x: usize, y: usize, rgba: u32);
    fn draw(&mut self);
    fn dump_frame(&self, file: &mut File) -> io::Result<()>;
}

pub struct NoVideo;

impl VideoOutput for NoVideo {
    fn render_pixel(&mut self, _x: usize, _y: usize, _rgba: u32) {}
    fn draw(&mut self) {}
    fn dump_frame(&self, _file: &mut File) -> io::Result<()> {
        Ok(())
    }
}

pub type VideoOutputBox = Box<dyn VideoOutput>;
