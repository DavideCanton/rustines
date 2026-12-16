use rhai::{Engine, INT};
use rustines_core::{
    Output,
    render::{Border, Drawable, Rect, RenderingLayer},
};
use rustines_gui::{FontFactory, TextLocation, constants as C};

#[derive(Clone)]
pub struct UIWrapper {
    output: *mut Output,
    font_factory: *mut FontFactory,
}

impl UIWrapper {
    pub fn new(output: &mut Output, font_factory: &mut FontFactory) -> Self {
        Self {
            output: output as *mut Output,
            font_factory: font_factory as *mut FontFactory,
        }
    }

    pub fn register(engine: &mut Engine) {
        engine
            .register_type::<Self>()
            .register_fn("draw_text", Self::draw_text)
            .register_fn("draw_rect", Self::draw_rect)
            .register_fn("draw_fill_rect", Self::draw_fill_rect);
    }

    pub fn draw_text(&mut self, x: INT, y: INT, msg: &str) {
        if !msg.is_empty() {
            let text = self.get_font_factory().create_text(
                msg,
                C::MESSAGE_FONT_SIZE,
                TextLocation::Custom(x as usize, y as usize),
                C::INNER_SIZE.width as usize,
                C::INNER_SIZE.height as usize,
            );

            if let Some(text) = text {
                self.enqueue_drawable(text);
            }
        }
    }

    pub fn draw_rect(&mut self, x: INT, y: INT, w: INT, h: INT, b: INT, color: INT) {
        let rect = Rect::new(
            x as usize,
            y as usize,
            w as usize,
            h as usize,
            None,
            Some(Border::new(b as usize, color as u32)),
        );
        self.enqueue_drawable(rect);
    }

    pub fn draw_fill_rect(&mut self, x: INT, y: INT, w: INT, h: INT, f_color: INT) {
        let rect = Rect::new(
            x as usize,
            y as usize,
            w as usize,
            h as usize,
            Some(f_color as u32),
            None,
        );
        self.enqueue_drawable(rect);
    }

    fn enqueue_drawable<D: Drawable + 'static>(&mut self, drawable: D) {
        self.get_output()
            .render_queue_mut()
            .enqueue(RenderingLayer::Script, drawable, 1);
    }

    fn get_output(&mut self) -> &mut Output {
        unsafe { &mut *self.output }
    }

    fn get_font_factory(&mut self) -> &mut FontFactory {
        unsafe { &mut *self.font_factory }
    }
}
