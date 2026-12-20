//! Colours (measured on a capture of the game: docs/launcher-prompt.md) and fonts.

use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, FontId, Stroke};
use std::sync::Arc;

pub const BG: Color32 = Color32::from_rgb(0x0D, 0x14, 0x18);
pub const SIDE: Color32 = Color32::from_rgb(0x09, 0x0E, 0x12);
pub const CARD: Color32 = Color32::from_rgb(0x15, 0x1D, 0x23);
pub const CARD_HOVER: Color32 = Color32::from_rgb(0x1C, 0x27, 0x2F);
pub const EDGE: Color32 = Color32::from_rgb(0x34, 0x3F, 0x47);
pub const CONTROL_EDGE: Color32 = Color32::from_rgb(0x5B, 0x6F, 0x7C);
pub const TEXT: Color32 = Color32::from_rgb(0xE8, 0xFC, 0xFD);
pub const TEXT_2: Color32 = Color32::from_rgb(0x9C, 0xB9, 0xCA);
pub const TITLE: Color32 = Color32::from_rgb(0x9C, 0xDC, 0xE9);
pub const SOUL: Color32 = Color32::from_rgb(0x6C, 0xC4, 0xE2);
pub const ACTIVE: Color32 = Color32::from_rgb(0x26, 0x65, 0x78);
pub const EMBER: Color32 = Color32::from_rgb(0xDA, 0x73, 0x42);
pub const EMBER_HOVER: Color32 = Color32::from_rgb(0xE8, 0x8A, 0x5A);
pub const ERROR: Color32 = Color32::from_rgb(0xE0, 0x60, 0x5A);

/// The text's font.
pub fn text(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

/// The titles' font (its lower case is drawn as small capitals).
pub fn title(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("title".into()))
}

pub fn stroke(width: f32, colour: Color32) -> Stroke {
    Stroke::new(width, colour)
}

pub fn install(ctx: &egui::Context) {
    let mut f = FontDefinitions::empty();
    for (name, data) in [
        ("inter", &include_bytes!("../fonts/Inter.ttf")[..]),
        ("cinzel", &include_bytes!("../fonts/Cinzel-Bold.ttf")[..]),
    ] {
        f.font_data.insert(name.into(), Arc::new(FontData::from_static(data)));
    }
    let list = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    f.families.insert(FontFamily::Proportional, list(&["inter"]));
    f.families.insert(FontFamily::Monospace, list(&["inter"]));
    f.families.insert(FontFamily::Name("title".into()), list(&["cinzel", "inter"]));
    ctx.set_fonts(f);

    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = CARD;
    v.override_text_color = Some(TEXT);
    v.selection.bg_fill = ACTIVE;
    v.selection.stroke = stroke(1.0, TEXT);
    ctx.set_theme(egui::Theme::Dark);
    ctx.set_visuals(v);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = egui::vec2(12.0, 8.0);
        s.interaction.selectable_labels = false;
    });
}
