use std::{collections::HashMap, fs::File, io::Write};

use fontdue::{
    Font, FontSettings,
    layout::{CoordinateSystem, GlyphPosition, Layout, TextStyle},
};
use pixels::Pixels;
use rustines_core::{
    MessageLocation, VideoOutput, arch::utils::generate_ppm, video::MessageHandle,
};
use web_time::{Duration, Instant};

const FONT_PADDING: usize = 1;
const WHITE: u32 = 0xFFFFFFFF;
const BLACK: u32 = 0x000000FF;

const BG_COLOR: u32 = BLACK;
const TEXT_COLOR: u32 = WHITE;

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

struct RenderItem {
    glyphs: Vec<RenderedGlyph>,
    text_box: RenderedBox,
    until: Option<Instant>,
}

impl RenderItem {
    fn is_valid(&self) -> bool {
        self.until.map(|v| Instant::now() <= v).unwrap_or(true)
    }
}

pub struct PixelsVideoOutput {
    pixels: Pixels<'static>,
    width: usize,
    #[allow(unused)]
    height: usize,
    font: Font,
    layout: Layout,
    texts: HashMap<MessageHandle, RenderItem>,
}

impl PixelsVideoOutput {
    pub fn new(pixels: Pixels<'static>, width: usize, height: usize) -> Self {
        let font_data = include_bytes!("../fonts/PublicPixel.ttf");
        let font =
            Font::from_bytes(&font_data[..], FontSettings::default()).expect("Failed to load font");
        let layout = Layout::new(CoordinateSystem::PositiveYDown);

        Self {
            pixels,
            width,
            height,
            font,
            layout,
            texts: HashMap::new(),
        }
    }

    fn try_rendering_message(&mut self) {
        self.texts.retain(|_, item| item.is_valid());

        for item in self.texts.values() {
            render_text(self.pixels.frame_mut(), self.width, item);
        }
    }
}

impl VideoOutput for PixelsVideoOutput {
    #[inline(always)]
    fn render_pixel(&mut self, x: usize, y: usize, rgba: u32) {
        let buf = self.pixels.frame_mut();
        render_pixel_into_buf(buf, x, y, self.width, rgba);
    }

    fn draw(&mut self) {
        self.try_rendering_message();
        self.pixels.render().unwrap();
    }

    fn dump_frame(&self, file: &mut File) -> std::io::Result<()> {
        let buf = self.pixels.frame();
        let data = generate_ppm(256, 240, buf, true);
        file.write_all(&data)?;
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

        let glyphs = self.layout.glyphs().clone();
        if glyphs.is_empty() {
            return;
        }

        let last = glyphs.last().unwrap();
        let width = ((last.x.round() as usize + last.width) + FONT_PADDING * 2).min(self.width);
        let height = (glyphs
            .iter()
            .map(|g| g.y.round() as usize + g.height)
            .max()
            .unwrap()
            + FONT_PADDING * 2)
            .min(self.height);

        let x_start = match location {
            MessageLocation::TopLeft | MessageLocation::BottomLeft => 0,
            MessageLocation::Custom(x, _) => x as usize,
            _ => self.width.saturating_sub(width),
        };
        let y_start = match location {
            MessageLocation::TopLeft | MessageLocation::TopRight => 0,
            MessageLocation::Custom(_, y) => y as usize,
            _ => self.height.saturating_sub(height),
        };

        let render_item = RenderItem {
            until: seconds.map(|s| Instant::now() + Duration::from_secs(s)),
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

        self.texts.insert(handle, render_item);
    }

    fn hide_message(&mut self, id: MessageHandle) {
        self.texts.remove(&id);
    }
}

#[inline(always)]
fn render_pixel_into_buf(buf: &mut [u8], x: usize, y: usize, w: usize, rgba: u32) {
    let i = (y * w + x) * 4;
    buf[i..i + 4].copy_from_slice(&rgba.to_be_bytes());
}

fn render_text(frame: &mut [u8], width: usize, item: &RenderItem) {
    let text_box = &item.text_box;

    for y in text_box.y..text_box.y + text_box.height {
        for x in text_box.x..text_box.x + text_box.width {
            render_pixel_into_buf(frame, x, y, width, BG_COLOR);
        }
    }

    for g in &item.glyphs {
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
                    render_pixel_into_buf(frame, px, py, width, TEXT_COLOR);
                }
            }
        }
    }
}
