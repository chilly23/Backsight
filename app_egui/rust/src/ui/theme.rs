use std::sync::Arc;

use egui::epaint::text::VariationCoords;
use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{Align, Color32, FontFamily, FontId, Galley, Ui};

/// Graphite neutrals, the yellow of survey markers for the one action that
/// matters, red for a tail.
#[derive(PartialEq, Eq)]
pub struct Palette {
    pub ground: Color32,
    pub surface: Color32,
    pub raised: Color32,
    pub ink: Color32,
    pub soft: Color32,
    /// Hairlines. Always drawn on the ground.
    pub line: Color32,
    pub alarm: Color32,
    pub on_alarm: Color32,
}

pub const YELLOW: Color32 = Color32::from_rgb(0xF2, 0xC8, 0x1D);
pub const ON_YELLOW: Color32 = Color32::from_rgb(0x17, 0x18, 0x16);

pub static LIGHT: Palette = Palette {
    ground: Color32::from_rgb(0xF6, 0xF6, 0xF4),
    surface: Color32::WHITE,
    raised: Color32::from_rgb(0xE8, 0xE8, 0xE4),
    ink: Color32::from_rgb(0x17, 0x18, 0x16),
    soft: Color32::from_rgb(0x55, 0x57, 0x4F),
    line: Color32::from_rgb(0xDB, 0xDB, 0xD9),
    alarm: Color32::from_rgb(0xBC, 0x2A, 0x18),
    on_alarm: Color32::WHITE,
};

pub static DARK: Palette = Palette {
    ground: Color32::from_rgb(0x14, 0x15, 0x13),
    surface: Color32::from_rgb(0x1E, 0x1F, 0x1C),
    raised: Color32::from_rgb(0x2C, 0x2E, 0x2A),
    ink: Color32::from_rgb(0xF0, 0xF0, 0xEB),
    soft: Color32::from_rgb(0xAB, 0xAD, 0xA5),
    line: Color32::from_rgb(0x33, 0x34, 0x31),
    alarm: Color32::from_rgb(0xFF, 0x7B, 0x66),
    on_alarm: Color32::from_rgb(0x17, 0x18, 0x16),
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Type {
    /// The largest text on a screen. It is already big, so it grows less than
    /// the rest when the user asks for larger text.
    Statement,
    Title,
    Heading,
    Body,
    Strong,
    Tab,
    TabOn,
}

/// The sizes that Android is asked to scale, in this order.
pub const SIZES: [f32; 5] = [38.0, 28.0, 20.0, 17.0, 16.0];

/// Everything that decides how the parts look in one frame.
#[derive(Clone, Copy)]
pub struct Look {
    pub p: &'static Palette,
    /// How much larger the user wants each of [`SIZES`].
    pub scales: [f32; 5],
    /// Takes taps. False for whatever lies under another screen or a panel.
    pub live: bool,
    /// The user has turned animations off.
    pub still: bool,
}

impl Look {
    pub fn scale(&self) -> f32 {
        self.scales[3]
    }

    /// Size, line height, weight and letter spacing.
    fn metrics(&self, t: Type) -> (f32, f32, f32, f32) {
        let (i, line, weight, spacing, most) = match t {
            Type::Statement => (0, 42.0, 600.0, -0.8, 1.3),
            Type::Title => (1, 34.0, 600.0, -0.4, f32::MAX),
            Type::Heading => (2, 26.0, 600.0, 0.0, f32::MAX),
            Type::Body => (3, 24.0, 400.0, 0.0, f32::MAX),
            Type::Strong => (3, 24.0, 600.0, 0.0, f32::MAX),
            Type::Tab => (4, 22.5, 400.0, 0.0, 1.1),
            Type::TabOn => (4, 22.5, 600.0, 0.0, 1.1),
        };
        let s = self.scales[i].min(most);
        (SIZES[i] * s, line * s, weight, spacing * s)
    }

    pub fn font(&self, t: Type) -> FontId {
        FontId::new(self.metrics(t).0, FontFamily::Proportional)
    }

    pub fn line_height(&self, t: Type) -> f32 {
        self.metrics(t).1
    }

    pub fn lay(&self, ui: &Ui, text: &str, t: Type, color: Color32, width: f32, rows: usize) -> Arc<Galley> {
        self.lay_aligned(ui, text, t, color, width, rows, Align::Min)
    }

    #[expect(clippy::too_many_arguments)]
    pub fn lay_aligned(
        &self,
        ui: &Ui,
        text: &str,
        t: Type,
        color: Color32,
        width: f32,
        rows: usize,
        align: Align,
    ) -> Arc<Galley> {
        let (size, line, weight, spacing) = self.metrics(t);
        let format = TextFormat {
            font_id: FontId::new(size, FontFamily::Proportional),
            line_height: Some(line),
            extra_letter_spacing: spacing,
            coords: VariationCoords::new([(b"wght", weight)]),
            color,
            ..TextFormat::default()
        };
        let mut job = LayoutJob::single_section(text.to_owned(), format);
        job.wrap = TextWrapping { max_width: width.max(1.0), max_rows: rows, ..TextWrapping::default() };
        job.halign = align;
        ui.painter().layout_job(job)
    }
}
