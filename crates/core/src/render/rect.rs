use crate::render::{Border, Drawable, VideoOutput};

pub struct Rect {
    x: usize,
    y: usize,
    width: usize,
    height: usize,
    fill_color: Option<u32>,
    border: Option<Border>,
}

impl Rect {
    pub fn new(
        x: usize,
        y: usize,
        width: usize,
        height: usize,
        fill_color: Option<u32>,
        border: Option<Border>,
    ) -> Self {
        Rect {
            x,
            y,
            width,
            height,
            fill_color,
            border,
        }
    }
}

impl Drawable for Rect {
    fn render(&self, video: &mut dyn VideoOutput) {
        let mut bw = 0;

        // Draw border (if present)
        if let Some(border) = &self.border {
            bw = border.width;
            let bc = border.color;
            for x in self.x..self.x + self.width {
                for y in self.y..self.y + self.height {
                    let px = x - self.x;
                    let py = y - self.y;
                    if px < bw
                        || px >= self.width.saturating_sub(bw)
                        || py < bw
                        || py >= self.height.saturating_sub(bw)
                    {
                        video.render_pixel(x, y, bc);
                    }
                }
            }
        }

        // Fill interior (if fill color is present)
        if let Some(fc) = self.fill_color {
            for x in self.x..self.x + self.width {
                for y in self.y..self.y + self.height {
                    let px = x - self.x;
                    let py = y - self.y;
                    if bw == 0
                        || (px >= bw
                            && px < self.width.saturating_sub(bw)
                            && py >= bw
                            && py < self.height.saturating_sub(bw))
                    {
                        video.render_pixel(x, y, fc);
                    }
                }
            }
        }
    }
}
