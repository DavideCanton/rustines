use fontdue::{
    Font, FontSettings,
    layout::{CoordinateSystem, GlyphPosition, Layout, TextStyle},
};
use rustines_core::render::{Drawable, VideoOutput};

const FONT_PADDING: usize = 1;
const WHITE: u32 = 0xFFFFFFFF;
const BLACK: u32 = 0x000000FF;

const BG_COLOR: u32 = BLACK;
const TEXT_COLOR: u32 = WHITE;

#[derive(PartialEq, Eq, Clone, Copy)]
pub enum TextLocation {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    Custom(usize, usize),
}

impl TextLocation {
    pub fn is_custom(&self) -> bool {
        matches!(self, TextLocation::Custom(_, _))
    }
}

pub struct FontFactory {
    font: Font,
    layout: Layout,
}

impl FontFactory {
    pub fn new() -> Self {
        let font_data = include_bytes!("../fonts/PublicPixel.ttf");
        let font =
            Font::from_bytes(&font_data[..], FontSettings::default()).expect("Failed to load font");
        let layout = Layout::new(CoordinateSystem::PositiveYDown);

        Self { font, layout }
    }

    pub fn create_text(
        &mut self,
        message: &str,
        font_size: f32,
        location: TextLocation,
        screen_width: usize,
        screen_height: usize,
    ) -> Option<Text> {
        self.layout.clear();
        self.layout.append(
            &[&self.font],
            &TextStyle {
                text: &message.to_uppercase(),
                px: font_size,
                font_index: 0,
                user_data: (),
            },
        );

        let glyphs = self.layout.glyphs();
        if glyphs.is_empty() {
            return None;
        }

        let glyphs = glyphs.clone();

        let last = glyphs.last().unwrap();
        let width = ((last.x.round() as usize + last.width) + FONT_PADDING * 2).min(screen_width);
        let height = (glyphs
            .iter()
            .map(|g| g.y.round() as usize + g.height)
            .max()
            .unwrap()
            + FONT_PADDING * 2)
            .min(screen_height);

        let x_start = match location {
            TextLocation::TopLeft | TextLocation::BottomLeft => 0,
            TextLocation::Custom(x, _) => x,
            _ => screen_width.saturating_sub(width),
        };
        let y_start = match location {
            TextLocation::TopLeft | TextLocation::TopRight => 0,
            TextLocation::Custom(_, y) => y,
            _ => screen_height.saturating_sub(height),
        };

        let text = Text {
            glyphs: glyphs
                .into_iter()
                .map(|g| RenderedGlyph {
                    glyph_pos: g,
                    bitmap: self.font.rasterize_config(g.key).1,
                })
                .collect(),
            text_box: RenderedBox {
                x: x_start,
                y: y_start,
                width,
                height,
            },
        };

        Some(text)
    }
}

struct RenderedGlyph {
    glyph_pos: GlyphPosition,
    bitmap: Vec<u8>,
}

struct RenderedBox {
    x: usize,
    y: usize,
    width: usize,
    height: usize,
}

pub struct Text {
    glyphs: Vec<RenderedGlyph>,
    text_box: RenderedBox,
}

impl Drawable for Text {
    fn render(&self, video: &mut dyn VideoOutput) {
        let text_box = &self.text_box;

        for y in text_box.y..text_box.y + text_box.height {
            for x in text_box.x..text_box.x + text_box.width {
                video.render_pixel(x, y, BG_COLOR);
            }
        }

        for g in &self.glyphs {
            let w = g.glyph_pos.width;
            let h = g.glyph_pos.height;
            let x = text_box.x + FONT_PADDING + g.glyph_pos.x.round() as usize;
            let y = text_box.y + FONT_PADDING + g.glyph_pos.y.round() as usize;

            for by in 0..h {
                for bx in 0..w {
                    let alpha = g.bitmap[by * w + bx];
                    if alpha >= 128 {
                        let px = x + bx;
                        let py = y + by;
                        video.render_pixel(px, py, TEXT_COLOR);
                    }
                }
            }
        }
    }
}
