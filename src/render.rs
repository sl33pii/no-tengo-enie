//! Drawing the popup with cairo + pango. Produces an in-memory image; uploading it
//! to Wayland is `popup.rs`'s job.

use std::f64::consts::PI;

use pangocairo::{cairo, pango};

use crate::config::{colors, fonts, layout::*};

/// Numbers shown as shortcuts (1..9).
const MAX_HINTS: usize = 9;

/// Popup size in logical pixels for `count` variants.
pub fn logical_size(count: usize) -> (i32, i32) {
    let n = count as i32;
    let width = PADDING * 2 + n * CELL_WIDTH + (n - 1) * GAP;
    let height = PADDING * 2 + CELL_HEIGHT;
    (width, height)
}

/// Draws the popup at `scale` (1 = no HiDPI).
pub fn draw(candidates: &[String], selected: usize, scale: i32) -> Result<cairo::ImageSurface, cairo::Error> {
    let (width, height) = logical_size(candidates.len());
    let image = cairo::ImageSurface::create(cairo::Format::ARgb32, width * scale, height * scale)?;
    {
        let cr = cairo::Context::new(&image)?;
        cr.scale(scale as f64, scale as f64);
        draw_frame(&cr, width as f64, height as f64)?;

        let candidate_font = pango::FontDescription::from_string(fonts::CANDIDATE);
        let hint_font = pango::FontDescription::from_string(fonts::HINT);
        for (i, text) in candidates.iter().enumerate() {
            let cell = Cell {
                x: (PADDING + i as i32 * (CELL_WIDTH + GAP)) as f64,
                y: PADDING as f64,
                selected: i == selected,
            };
            cell.draw_background(&cr)?;
            cell.draw_text(&cr, &candidate_font, text);
            if i < MAX_HINTS {
                cell.draw_hint(&cr, &hint_font, &(i + 1).to_string());
            }
        }
    }
    image.flush();
    Ok(image)
}

/// Rounded background with a 1px border.
fn draw_frame(cr: &cairo::Context, width: f64, height: f64) -> Result<(), cairo::Error> {
    rounded_rect(cr, 0.5, 0.5, width - 1.0, height - 1.0, CORNER_RADIUS);
    set_color(cr, colors::BACKGROUND);
    cr.fill_preserve()?;
    set_color(cr, colors::BORDER);
    cr.set_line_width(1.0);
    cr.stroke()
}

/// One popup cell (one variant), with its position in logical pixels.
struct Cell {
    x: f64,
    y: f64,
    selected: bool,
}

impl Cell {
    const W: f64 = CELL_WIDTH as f64;
    const H: f64 = CELL_HEIGHT as f64;

    fn draw_background(&self, cr: &cairo::Context) -> Result<(), cairo::Error> {
        if !self.selected {
            return Ok(());
        }
        rounded_rect(cr, self.x, self.y, Self::W, Self::H, CELL_CORNER_RADIUS);
        set_color(cr, colors::SELECTED_BACKGROUND);
        cr.fill()
    }

    /// The variant, centred at the top.
    fn draw_text(&self, cr: &cairo::Context, font: &pango::FontDescription, text: &str) {
        let layout = text_layout(cr, font, text);
        let (w, _) = layout.pixel_size();
        cr.move_to(self.x + (Self::W - w as f64) / 2.0, self.y + 2.0);
        set_color(cr, if self.selected { colors::SELECTED_TEXT } else { colors::TEXT });
        pangocairo::functions::show_layout(cr, &layout);
    }

    /// The shortcut number, centred at the bottom.
    fn draw_hint(&self, cr: &cairo::Context, font: &pango::FontDescription, text: &str) {
        let layout = text_layout(cr, font, text);
        let (w, h) = layout.pixel_size();
        cr.move_to(self.x + (Self::W - w as f64) / 2.0, self.y + Self::H - h as f64 - 2.0);
        set_color(cr, if self.selected { colors::SELECTED_TEXT } else { colors::HINT });
        pangocairo::functions::show_layout(cr, &layout);
    }
}

fn text_layout(cr: &cairo::Context, font: &pango::FontDescription, text: &str) -> pango::Layout {
    let layout = pangocairo::functions::create_layout(cr);
    layout.set_font_description(Some(font));
    layout.set_text(text);
    layout
}

/// Colour as 0xRRGGBB.
fn set_color(cr: &cairo::Context, rgb: u32) {
    let channel = |shift: u32| ((rgb >> shift) & 0xff) as f64 / 255.0;
    cr.set_source_rgb(channel(16), channel(8), channel(0));
}

fn rounded_rect(cr: &cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -PI / 2.0, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, PI / 2.0);
    cr.arc(x + r, y + h - r, r, PI / 2.0, PI);
    cr.arc(x + r, y + r, r, PI, 1.5 * PI);
    cr.close_path();
}
