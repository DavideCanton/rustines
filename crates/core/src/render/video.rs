use std::{fs::File, io};

#[derive(PartialEq, Eq, Clone, Copy)]
pub enum MessageLocation {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    Custom(usize, usize),
}

impl MessageLocation {
    pub fn is_custom(&self) -> bool {
        matches!(self, MessageLocation::Custom(_, _))
    }
}

pub type MessageHandle = u64;

pub trait VideoOutput {
    fn render_pixel(&mut self, x: usize, y: usize, rgba: u32);
    fn draw(&mut self);
    fn dump_frame(&self, file: &mut File) -> io::Result<()>;
    fn display_message(
        &mut self,
        message: &str,
        secs: Option<u64>,
        font_size: f32,
        location: MessageLocation,
        handle: MessageHandle,
    );
    fn hide_message(&mut self, id: MessageHandle);
}

pub struct NoVideo;

impl VideoOutput for NoVideo {
    fn render_pixel(&mut self, _x: usize, _y: usize, _rgba: u32) {}
    fn draw(&mut self) {}
    fn dump_frame(&self, _file: &mut File) -> io::Result<()> {
        Ok(())
    }
    fn display_message(
        &mut self,
        _message: &str,
        _secs: Option<u64>,
        _font_size: f32,
        _location: MessageLocation,
        _handle: MessageHandle,
    ) {
    }

    fn hide_message(&mut self, _id: MessageHandle) {}
}

pub type VideoOutputBox = Box<dyn VideoOutput>;
