//! The game's PC settings that are a list of values in its settings file, with their texts: one
//! row each on the launcher's pages (the game's own PC menu had them until 2026-12-24; the user:
//! only in the launcher). Their ids, values and defaults are the game's (`pcsettings::items`,
//! `graphics_items` and `game_items` in the runtime).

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
    pub label: &'static str,
    pub hint: &'static str,
    /// The values' names; a value is its place in the list, from `first`.
    pub values: &'static [&'static str],
    pub first: u32,
    pub default: u32,
}

const fn row(card: Card, id: &'static str, default: u32, label: &'static str, hint: &'static str, values: &'static [&'static str]) -> Setting {
    Setting { id, card, label, hint, values, first: 0, default }
}

use Card::*;

const NO_YES: &[&str] = &["No", "Sí"];

pub const SETTINGS: &[Setting] = &[
    row(Upscaler, "UpscaleMode", 1, "Modo de reescalado", "Rendimiento da más fps; Calidad se ve más nítido.", &["Native AA", "Calidad", "Equilibrado", "Rendimiento", "Ultra Rendimiento"]),
    row(Upscaler, "DlssModel", 0, "Modelo de DLSS", "Con el predeterminado, NVIDIA elige el mejor para cada modo.", &["Predeterminado", "J", "K", "L", "M"]),
    row(Upscaler, "RenderScale", 0, "Resolución de dibujado", "Más baja da más fps; más alta se ve más nítida.", &["La del juego", "50 %", "60 %", "67 %", "75 %", "85 %", "100 %", "125 %", "150 %", "200 %"]),
    Setting { first: 1, ..row(FrameGeneration, "FrameGeneration", 1, "Fotogramas por cada uno del juego", "3x y 4x piden más a la tarjeta y a la memoria.", &["2x", "3x", "4x"]) },
    row(Screen, "WindowMode", 2, "Modo de ventana", "Alt+Intro cambia entre ventana y pantalla completa.", &["Ventana", "Sin bordes", "Pantalla completa"]),
    row(Screen, "FrameRateLimit", 1, "Límite de fps", "El original es 60.", &["30 fps", "60 fps", "Sin límite"]),
    row(Screen, "HdrOutput", 0, "HDR", "En automático se usa si el HDR de Windows está activado.", &["Automático", "Desactivado"]),
    row(Screen, "AspectRatio", 1, "Relación de aspecto", "La forma de la imagen.", &["Automática", "16:9", "16:10", "21:9", "32:9"]),
    row(Quality, "GeometryDetail", 0, "Detalle de la geometría", "Lo fino que se ven la piedra y los muros.", &["El del juego", "Bajo", "Estándar", "Alto", "Muy alto", "Ultra"]),
    row(Quality, "ShadowDistance", 0, "Distancia de las sombras", "Hasta dónde llegan las sombras del sol. Más corta da más fps.", &["Completa", "60 m", "40 m", "25 m"]),
    row(Quality, "TextureFiltering", 0, "Filtrado de texturas", "Texturas más nítidas vistas de lado.", &["El del juego", "8x", "16x"]),
    row(Quality, "Sharpness", 0, "Nitidez", "Enfoca la imagen. El original no lo hace.", &["No", "25 %", "50 %", "75 %", "100 %"]),
    row(Quality, "MouseMotionBlur", 2, "Desenfoque de movimiento", "Sin desenfoque, las plantas se ven nítidas al mover la cámara.", &["El del juego", "Reducido", "Sin desenfoque"]),
    row(Quality, "Bloom", 1, "Resplandor", "El brillo alrededor de las luces.", NO_YES),
    row(Quality, "Vignette", 1, "Viñeta", "El oscurecimiento de los bordes de la imagen.", NO_YES),
    row(Interface, "UiSize", 0, "Tamaño de menús y HUD", "", &["100 %", "90 %", "80 %", "70 %"]),
    row(Interface, "HudMargin", 0, "Margen del HUD", "Separa el HUD de los bordes de la pantalla.", &["Ninguno", "5 %", "10 %", "15 %", "20 %"]),
    row(Interface, "HudArea", 0, "Zona del HUD", "Mantiene el HUD en el centro en pantallas anchas.", &["Todo el ancho", "16:9", "21:9"]),
    row(Interface, "ButtonPrompts", 0, "Botones que se muestran", "En automático, los del mando o teclado que uses.", &["Automático", "PlayStation", "Xbox", "Teclado y ratón"]),
    row(Interface, "PerfOverlay", 0, "Overlay de rendimiento", "F10 lo muestra y lo oculta durante la partida.", &["Desactivado", "Solo fps", "Completo"]),
    row(Sound, "AudioOutput", 0, "Salida de sonido", "", &["Automática", "Auriculares", "Altavoces estéreo", "5.1", "7.1", "Sonic / Atmos"]),
    row(Sound, "PadSpeaker", 0, "Altavoz del mando", "Suma los sonidos del altavoz del mando a los del juego.", NO_YES),
    row(Game, "LanguageRegion", 0, "Región de idiomas", "Los idiomas que ofrece el juego. Asia tiene tailandés, coreano y chino.", &["La del juego", "América", "Europa", "Japón", "Asia"]),
    row(Game, "SaveFolder", 0, "Carpeta de las partidas", "", &["La de Lone Shade", "Documentos", "Juegos guardados"]),
    row(Game, "ImportSaves", 0, "Importar partidas de PS5", "Las que haya en la carpeta PS5 Saves, al empezar.", &["No", "Al empezar"]),
];

/// The quality presets' names, and each one's settings (`pcsettings::presets`); a mix of others is
/// none of them.
pub const PRESET: &str = "Calidad general";
pub const PRESET_HINT: &str = "Alta es la de PS5. Cambia los ajustes de abajo y la resolución de dibujado.";
pub const PRESET_CUSTOM: &str = "Personalizada";
pub const PRESETS: [(&str, [(&str, u32); 4]); 4] = [
    ("Baja", [("RenderScale", 3), ("GeometryDetail", 1), ("ShadowDistance", 3), ("TextureFiltering", 0)]),
    ("Media", [("RenderScale", 5), ("GeometryDetail", 2), ("ShadowDistance", 2), ("TextureFiltering", 0)]),
    ("Alta", [("RenderScale", 0), ("GeometryDetail", 0), ("ShadowDistance", 0), ("TextureFiltering", 0)]),
    ("Ultra", [("RenderScale", 6), ("GeometryDetail", 5), ("ShadowDistance", 0), ("TextureFiltering", 2)]),
];

pub fn place(id: &str) -> usize {
    SETTINGS.iter().position(|s| s.id == id).expect("a setting of the table")
}

/// The preset the values `at` (in `SETTINGS`' order) match.
pub fn preset(at: &[u32]) -> Option<usize> {
    PRESETS.iter().position(|(_, p)| p.iter().all(|(id, v)| at.get(place(id)) == Some(v)))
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
            assert!((s.default - s.first) < s.values.len() as u32, "{}", s.id);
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
