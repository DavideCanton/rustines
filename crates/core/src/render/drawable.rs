use crate::VideoOutput;

pub trait Drawable {
    fn render(&self, video: &mut dyn VideoOutput);
}
