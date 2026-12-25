//! The game's PC settings that are a list of values in its settings file: one row each on the
//! launcher's pages (the game's own PC menu had them until 2026-12-24; the user: only in the
//! launcher). Their ids, values and defaults are the game's (`pcsettings::items`,
//! `graphics_items` and `game_items` in the runtime); their texts are in `texts`.

/// The card a row is in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Card {
    /// With the upscaler, under its choice.
    Upscaler,
    FrameGeneration,
    Screen,
    /// Graphics' advanced settings.
    Quality,
    Interface,
    Sound,
    Game,
}

pub struct Setting {
    pub id: &'static str,
    pub card: Card,
    /// How many values it has; a value is its place in the list, from `first`.
    pub values: usize,
    pub first: u32,
    pub default: u32,
}

const fn row(card: Card, id: &'static str, default: u32, values: usize) -> Setting {
    Setting { id, card, values, first: 0, default }
}

use Card::*;

/// How many there are.
pub const COUNT: usize = 25;

pub const SETTINGS: [Setting; COUNT] = [
    row(Upscaler, "UpscaleMode", 1, 5),
    row(Upscaler, "DlssModel", 0, 5),
    row(Upscaler, "RenderScale", 0, 10),
    Setting { first: 1, ..row(FrameGeneration, "FrameGeneration", 1, 3) },
    row(Screen, "WindowMode", 2, 3),
    row(Screen, "FrameRateLimit", 1, 3),
    row(Screen, "HdrOutput", 0, 2),
    row(Screen, "AspectRatio", 1, 5),
    row(Quality, "GeometryDetail", 0, 6),
    row(Quality, "ShadowDistance", 0, 4),
    row(Quality, "TextureFiltering", 0, 3),
    row(Quality, "Sharpness", 0, 5),
    row(Quality, "MouseMotionBlur", 2, 3),
    row(Quality, "Bloom", 1, 2),
    row(Quality, "Vignette", 1, 2),
    row(Interface, "UiSize", 0, 4),
    row(Interface, "HudMargin", 0, 5),
    row(Interface, "HudArea", 0, 3),
    row(Interface, "ButtonPrompts", 0, 4),
    row(Interface, "PerfOverlay", 0, 3),
    row(Sound, "AudioOutput", 0, 6),
    row(Sound, "PadSpeaker", 0, 2),
    row(Game, "LanguageRegion", 0, 5),
    row(Game, "SaveFolder", 0, 3),
    row(Game, "ImportSaves", 0, 2),
];

/// The quality presets' settings (`pcsettings::presets`), from low to ultra; a mix of others is
/// none of them.
pub const PRESETS: [[(&str, u32); 4]; 4] = [
    [("RenderScale", 3), ("GeometryDetail", 1), ("ShadowDistance", 3), ("TextureFiltering", 0)],
    [("RenderScale", 5), ("GeometryDetail", 2), ("ShadowDistance", 2), ("TextureFiltering", 0)],
    [("RenderScale", 0), ("GeometryDetail", 0), ("ShadowDistance", 0), ("TextureFiltering", 0)],
    [("RenderScale", 6), ("GeometryDetail", 5), ("ShadowDistance", 0), ("TextureFiltering", 2)],
];

pub fn place(id: &str) -> usize {
    SETTINGS.iter().position(|s| s.id == id).expect("a setting of the table")
}

/// The preset the values `at` (in `SETTINGS`' order) match.
pub fn preset(at: &[u32]) -> Option<usize> {
    PRESETS.iter().position(|p| p.iter().all(|(id, v)| at.get(place(id)) == Some(v)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_the_games() {
        // (Every id, its number of values and its default as the runtime's source has them.)
        let src = include_str!("../../runtime/src/pcsettings/mod.rs");
        for s in SETTINGS {
            assert!(src.contains(&format!("s(\"{}\")", s.id)) || src.contains(&format!("toggle(\"{}\"", s.id)), "{}", s.id);
            assert!((s.default - s.first) < s.values as u32, "{}", s.id);
            assert_eq!(SETTINGS.iter().filter(|o| o.id == s.id).count(), 1, "{}", s.id);
        }
    }

    #[test]
    fn defaults_are_the_high_preset() {
        let at: Vec<u32> = SETTINGS.iter().map(|s| s.default).collect();
        assert_eq!(preset(&at), Some(2));
        let mut mixed = at.clone();
        mixed[place("ShadowDistance")] = 1;
        assert_eq!(preset(&mixed), None);
    }
}
