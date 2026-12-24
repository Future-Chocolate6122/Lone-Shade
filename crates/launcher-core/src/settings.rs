//! The game's PC settings file (pcsettings.txt) as the launchers read and write it, and the
//! settings the new launcher shows: the intro, the anti-aliasing, the textures and Frame
//! Generation.

use std::path::Path;

/// A PC setting's value in pcsettings.txt (`Setting_PC_<id> = <n>`).
pub fn get(file: &Path, id: &str) -> Option<u32> {
    let key = format!("Setting_PC_{id}");
    dsconfig::paths::read_kv(file).into_iter().find(|(k, _)| *k == key).and_then(|(_, v)| v.parse().ok())
}

/// Sets PC settings in pcsettings.txt (its other lines kept as they are).
pub fn set(path: &Path, values: &[(&str, u32)]) -> std::io::Result<()> {
    // (A file that is there but cannot be read is left as it is: its settings would be lost.)
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => "# PC settings, written by the launcher and the game\n".into(),
        Err(e) => return Err(e),
    };
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    for (id, v) in values {
        let key = format!("Setting_PC_{id}");
        let line = format!("{key} = {v}");
        match lines.iter().position(|l| l.split_once('=').is_some_and(|(k, _)| k.trim() == key)) {
            Some(i) => lines[i] = line,
            None => lines.push(line),
        }
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, lines.join("\n") + "\n")
}

/// The Texture Detail setting's id and values.
const TEXTURES: &str = "TextureDetail";
const TEX_AUTOMATIC: u32 = 0;
const TEX_FULL: u32 = 1;
const TEX_REDUCED: u32 = 2;
/// A card with less video memory than this is given the reduced textures by Automatic: the
/// game's own limit (`native::exec::TEX_AUTO_BELOW_MIB`).
const FULL_FROM_MIB: u64 = 11264;

/// Whether full textures are right for a card with `vram` bytes of video memory, as the game's
/// Automatic decides it (an unknown size, 0, counts as enough there).
pub fn full_textures_recommended(vram: u64) -> bool {
    vram == 0 || vram >> 20 >= FULL_FROM_MIB
}

/// Whether the settings file gives a card with `vram` bytes the full textures.
pub fn full_textures(file: &Path, vram: u64) -> bool {
    match get(file, TEXTURES) {
        Some(TEX_FULL) => true,
        Some(TEX_REDUCED) => false,
        _ => full_textures_recommended(vram),
    }
}

/// Chooses the full or the reduced textures: the recommended one as Automatic, which also
/// reduces them when video memory runs short.
pub fn set_full_textures(file: &Path, vram: u64, full: bool) -> std::io::Result<()> {
    let v = match full {
        _ if full == full_textures_recommended(vram) => TEX_AUTOMATIC,
        true => TEX_FULL,
        false => TEX_REDUCED,
    };
    set(file, &[(TEXTURES, v)])
}

const ANTI_ALIASING: &str = "AntiAliasing";

/// The Anti-Aliasing / Upscaler setting, by the codes the file keeps (`pcsettings::AA_*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AntiAliasing {
    Taa = 0,
    Off = 1,
    Dlss = 2,
    Fsr = 3,
    Xess = 4,
}

use AntiAliasing::{Dlss, Fsr, Off, Taa, Xess};

/// The setting as the file has it (None: never chosen).
pub fn anti_aliasing(file: &Path) -> Option<AntiAliasing> {
    let v = get(file, ANTI_ALIASING)?;
    Some([Taa, Off, Dlss, Fsr, Xess].into_iter().find(|a| *a as u32 == v).unwrap_or(Taa))
}

pub fn set_anti_aliasing(file: &Path, a: AntiAliasing) -> std::io::Result<()> {
    set(file, &[(ANTI_ALIASING, a as u32)])
}

/// What can be chosen: DLSS on a card that has it (`dlss_card`; its file may still be fetched),
/// FSR and XeSS where their libraries are in the upscalers folder, the game's TAA and none.
pub fn anti_aliasing_offered(upscalers: &Path, dlss_card: bool) -> Vec<AntiAliasing> {
    let here = |names: &[&str]| names.iter().all(|n| upscalers.join(n).is_file());
    let mut v = Vec::new();
    if dlss_card && here(&["sl.interposer.dll", "sl.common.dll", "sl.dlss.dll"]) {
        v.push(Dlss);
    }
    if here(&["amd_fidelityfx_loader_vk.dll", "amd_fidelityfx_upscaler_vk.dll"]) {
        v.push(Fsr);
    }
    if here(&["libxess.dll"]) {
        v.push(Xess);
    }
    v.extend([Taa, Off]);
    v
}

const FRAME_GENERATION: &str = "FrameGeneration";
/// 0: DLSS's where the card and NVIDIA's files have it, else FSR's; 1: FSR's.
const FRAME_GENERATION_KIND: &str = "FrameGenerationKind";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameGeneration {
    Off,
    /// DLSS Frame Generation.
    Nvidia,
    /// FSR Frame Generation.
    Amd,
}

/// Frame Generation as the file has it (2x, 3x and 4x alike) on a card that has DLSS's or not
/// (None: never chosen).
pub fn frame_generation(file: &Path, dlss_card: bool) -> Option<FrameGeneration> {
    Some(match get(file, FRAME_GENERATION)? {
        0 => FrameGeneration::Off,
        _ if dlss_card && get(file, FRAME_GENERATION_KIND) != Some(1) => FrameGeneration::Nvidia,
        _ => FrameGeneration::Amd,
    })
}

/// Turns Frame Generation on (2x; 3x or 4x chosen in the game stay) or off. FSR's on a card
/// without DLSS's is the game's own choice there: a later card with it starts with DLSS's.
pub fn set_frame_generation(file: &Path, dlss_card: bool, to: FrameGeneration) -> std::io::Result<()> {
    let on = get(file, FRAME_GENERATION).filter(|&v| v != 0).unwrap_or(1);
    match to {
        FrameGeneration::Off => set(file, &[(FRAME_GENERATION, 0)]),
        FrameGeneration::Nvidia => set(file, &[(FRAME_GENERATION, on), (FRAME_GENERATION_KIND, 0)]),
        FrameGeneration::Amd => set(file, &[(FRAME_GENERATION, on), (FRAME_GENERATION_KIND, dlss_card as u32)]),
    }
}

/// What can be chosen: DLSS's on a card that has it (its files may still be fetched), FSR's where
/// its library is in the upscalers folder, and none.
pub fn frame_generation_offered(upscalers: &Path, dlss_card: bool) -> Vec<FrameGeneration> {
    let here = |names: &[&str]| names.iter().all(|n| upscalers.join(n).is_file());
    let mut v = vec![FrameGeneration::Off];
    if dlss_card && here(&["sl.interposer.dll", "sl.common.dll", "sl.dlss_g.dll", "sl.reflex.dll", "sl.pcl.dll"]) {
        v.push(FrameGeneration::Nvidia);
    }
    if here(&["amd_fidelityfx_framegeneration_vk.dll"]) {
        v.push(FrameGeneration::Amd);
    }
    v
}

/// The screen the game shows on and its mode in fullscreen, as display.txt beside the settings
/// keeps them (`crate::display` in the runtime): the primary screen, the desktop's resolution and
/// the automatic rate where nothing was chosen.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Display {
    /// Windows' name of it; empty: the primary one.
    pub screen: String,
    pub resolution: Option<(u32, u32)>,
    /// 0: automatic.
    pub hz: u32,
}

fn display_file(settings: &Path) -> std::path::PathBuf {
    settings.with_file_name("display.txt")
}

pub fn display(settings: &Path) -> Display {
    let mut d = Display::default();
    for (k, v) in dsconfig::paths::read_kv(&display_file(settings)) {
        match k.as_str() {
            "monitor" => d.screen = v,
            "resolution" => d.resolution = v.split_once('x').and_then(|(w, h)| Some((w.trim().parse().ok()?, h.trim().parse().ok()?))),
            "refresh" => d.hz = v.parse().unwrap_or(0),
            _ => {}
        }
    }
    d
}

pub fn set_display(settings: &Path, d: &Display) -> std::io::Result<()> {
    let resolution = d.resolution.map(|(w, h)| format!("{w}x{h}")).unwrap_or_default();
    if let Some(dir) = settings.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(display_file(settings), format!("# Display choices, written by the launcher\nmonitor={}\nresolution={resolution}\nrefresh={}\n", d.screen, d.hz))
}

/// The sound output's id, as audio-device.txt beside the settings keeps it (empty: Windows'
/// default).
pub fn sound_device(settings: &Path) -> String {
    std::fs::read_to_string(settings.with_file_name("audio-device.txt")).map(|t| t.trim().to_string()).unwrap_or_default()
}

pub fn set_sound_device(settings: &Path, id: &str) -> std::io::Result<()> {
    if let Some(dir) = settings.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(settings.with_file_name("audio-device.txt"), format!("{id}\n"))
}

const SKIP_INTRO: &str = "SkipIntro";

/// Whether the logos and the opening movie are skipped when the game starts.
pub fn skip_intro(file: &Path) -> bool {
    get(file, SKIP_INTRO) == Some(1)
}

pub fn set_skip_intro(file: &Path, on: bool) -> std::io::Result<()> {
    set(file, &[(SKIP_INTRO, on as u32)])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str) -> std::path::PathBuf {
        let f = std::env::temp_dir().join(format!("launcher-core-{}-{name}.txt", std::process::id()));
        let _ = std::fs::remove_file(&f);
        f
    }

    const GB: u64 = 1 << 30;

    #[test]
    fn the_recommended_textures_follow_the_video_memory() {
        // (As cards report it, a little under their name's size.)
        for (mib, full) in [(6_000, false), (8_151, false), (10_240, false), (11_264, true), (12_282, true), (16_376, true)] {
            assert_eq!(full_textures_recommended(mib << 20), full, "{mib} MiB");
        }
    }

    #[test]
    fn choosing_textures_writes_automatic_for_the_recommended() {
        let f = file("textures");
        for (vram, full, want) in [(8 * GB, false, 0), (8 * GB, true, 1), (16 * GB, true, 0), (16 * GB, false, 2)] {
            set_full_textures(&f, vram, full).unwrap();
            assert_eq!(get(&f, TEXTURES), Some(want));
            assert_eq!(full_textures(&f, vram), full);
        }
        let _ = std::fs::remove_file(&f);
    }

    #[test]
    fn a_setting_leaves_the_other_lines_alone() {
        let f = file("lines");
        std::fs::write(&f, "# note\nSetting_PC_AntiAliasing = 2\nSetting_PC_FrameGeneration = 3\nother = x\n").unwrap();
        // 4x chosen in the game stays when it is on already.
        set_frame_generation(&f, true, FrameGeneration::Nvidia).unwrap();
        assert_eq!(get(&f, FRAME_GENERATION), Some(3));
        set_frame_generation(&f, true, FrameGeneration::Off).unwrap();
        set_frame_generation(&f, true, FrameGeneration::Nvidia).unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "# note\nSetting_PC_AntiAliasing = 2\nSetting_PC_FrameGeneration = 1\nother = x\nSetting_PC_FrameGenerationKind = 0\n");
        let _ = std::fs::remove_file(&f);
    }

    #[test]
    fn frame_generation_follows_the_card() {
        use FrameGeneration::*;
        let f = file("fg");
        assert_eq!(frame_generation(&f, true), None);
        // On from before the choice of kind: DLSS's on a card that has it.
        set(&f, &[(FRAME_GENERATION, 1)]).unwrap();
        assert_eq!(frame_generation(&f, true), Some(Nvidia));
        assert_eq!(frame_generation(&f, false), Some(Amd));
        for to in [Amd, Nvidia, Off] {
            set_frame_generation(&f, true, to).unwrap();
            assert_eq!(frame_generation(&f, true), Some(to));
        }
        // FSR's on a card without DLSS's, then a new card.
        set_frame_generation(&f, false, Amd).unwrap();
        assert_eq!(frame_generation(&f, true), Some(Nvidia));
        let _ = std::fs::remove_file(&f);
    }

    #[test]
    fn the_screen_and_the_sound_output_are_kept() {
        let dir = std::env::temp_dir().join(format!("launcher-core-{}-devices", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let f = dir.join("pcsettings.txt");
        assert_eq!(display(&f), Display::default());
        assert_eq!(sound_device(&f), "");
        let d = Display { screen: r"\\.\DISPLAY2".into(), resolution: Some((1920, 1080)), hz: 120 };
        set_display(&f, &d).unwrap();
        assert_eq!(display(&f), d);
        set_display(&f, &Display::default()).unwrap();
        assert_eq!(display(&f), Display::default());
        set_sound_device(&f, "{0.0.0}.{ab}").unwrap();
        assert_eq!(sound_device(&f), "{0.0.0}.{ab}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_intro_plays_until_it_is_skipped() {
        let f = file("intro");
        assert!(!skip_intro(&f));
        set_skip_intro(&f, true).unwrap();
        assert!(skip_intro(&f));
        assert_eq!(get(&f, "SkipIntro"), Some(1));
        set_skip_intro(&f, false).unwrap();
        assert!(!skip_intro(&f));
        let _ = std::fs::remove_file(&f);
    }

    #[test]
    fn anti_aliasing_is_kept_by_the_games_codes() {
        let f = file("aa");
        assert_eq!(anti_aliasing(&f), None);
        for (a, code) in [(Taa, 0), (Off, 1), (Dlss, 2), (Fsr, 3), (Xess, 4)] {
            set_anti_aliasing(&f, a).unwrap();
            assert_eq!(get(&f, ANTI_ALIASING), Some(code));
            assert_eq!(anti_aliasing(&f), Some(a));
        }
        let _ = std::fs::remove_file(&f);
    }

    #[test]
    fn only_what_this_pc_has_is_offered() {
        let d = std::env::temp_dir().join(format!("launcher-core-{}-upscalers", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        assert_eq!(anti_aliasing_offered(&d, true), [Taa, Off]);
        for n in ["sl.interposer.dll", "sl.common.dll", "sl.dlss.dll", "amd_fidelityfx_loader_vk.dll", "amd_fidelityfx_upscaler_vk.dll", "libxess.dll"] {
            std::fs::write(d.join(n), "x").unwrap();
        }
        assert_eq!(anti_aliasing_offered(&d, true), [Dlss, Fsr, Xess, Taa, Off]);
        assert_eq!(anti_aliasing_offered(&d, false), [Fsr, Xess, Taa, Off]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn an_unreadable_file_is_not_replaced() {
        let f = file("bytes");
        std::fs::write(&f, [0xFF, 0xFE, 0x00, 0xD8]).unwrap();
        assert!(set(&f, &[("FrameGeneration", 1)]).is_err());
        assert_eq!(std::fs::read(&f).unwrap(), [0xFF, 0xFE, 0x00, 0xD8]);
        let _ = std::fs::remove_file(&f);
    }
}
