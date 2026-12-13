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
    pub fn get_x_start(&self, screen_width: usize, box_width: usize) -> usize {
        match *self {
            TextLocation::TopLeft | TextLocation::BottomLeft => 0,
            TextLocation::Custom(x, _) => x,
            _ => screen_width.saturating_sub(box_width),
        }
    }
    pub fn get_y_start(&self, screen_height: usize, box_height: usize) -> usize {
        match *self {
            TextLocation::TopLeft | TextLocation::TopRight => 0,
            TextLocation::Custom(_, y) => y,
            _ => screen_height.saturating_sub(box_height),
        }
    }
}

pub struct FontFactory {
    font: Font,
    layout: Layout,
}

const FONT_DATA: &[u8] = include_bytes!("../../fonts/PublicPixel.ttf");

impl FontFactory {
    pub fn new() -> Self {
        Self {
            font: Font::from_bytes(FONT_DATA, FontSettings::default())
                .expect("Failed to load font"),
            layout: Layout::new(CoordinateSystem::PositiveYDown),
        }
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

        let box_width =
            ((last.x.round() as usize + last.width) + FONT_PADDING * 2).min(screen_width);
        let box_height = (glyphs
            .iter()
            .map(|g| g.y.round() as usize + g.height)
            .max()
            .unwrap()
            + FONT_PADDING * 2)
            .min(screen_height);

        let text_box = TextBox {
            x: location.get_x_start(screen_width, box_width),
            y: location.get_y_start(screen_height, box_height),
            width: box_width,
            height: box_height,
        };

        let text = Text {
            glyphs: glyphs
                .into_iter()
                .map(|g| TextGlyph {
                    glyph_pos: g,
                    bitmap: self.font.rasterize_config(g.key).1,
                })
                .collect(),
            text_box,
        };

        Some(text)
    }
}

struct TextGlyph {
    glyph_pos: GlyphPosition,
    bitmap: Vec<u8>,
}

struct TextBox {
    x: usize,
    y: usize,
    width: usize,
    height: usize,
}

pub struct Text {
    glyphs: Vec<TextGlyph>,
    text_box: TextBox,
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
            let pos = &g.glyph_pos;
            let w = pos.width;
            let h = pos.height;
            let x = text_box.x + FONT_PADDING + pos.x.round() as usize;
            let y = text_box.y + FONT_PADDING + pos.y.round() as usize;

            for by in 0..h {
                for bx in 0..w {
                    if g.bitmap[by * w + bx] >= 128 {
                        let px = x + bx;
                        let py = y + by;
                        video.render_pixel(px, py, TEXT_COLOR);
                    }
                }
            }
        }
    }
}
