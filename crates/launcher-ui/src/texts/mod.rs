//! Every text the launcher shows, in its four languages: `t()` has the current one's. A text
//! missing in a language does not compile, and the tests compare what they hold in `{}`.

mod de;
mod en;
mod es;
mod fr;

use dsconfig::game::{Problem, VERSION};
use launcher_core::prepare::{Cause, Stale, code_text};
use launcher_core::settings::{AntiAliasing, FrameGeneration};
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};

pub const APP: &str = "Lone Shade";
pub const GAME: &str = "Demon's Souls";

/// A row's texts (`options::SETTINGS`, in the same order).
pub struct SettingText {
    pub id: &'static str,
    pub label: &'static str,
    pub hint: &'static str,
    /// The values' names, in the values' order.
    pub values: &'static [&'static str],
}

const fn s(id: &'static str, label: &'static str, hint: &'static str, values: &'static [&'static str]) -> SettingText {
    SettingText { id, label, hint, values }
}

pub struct Texts {
    pub based_on: &'static str,
    pub nav_play: &'static str,
    pub nav_settings: &'static str,
    pub nav_graphics: &'static str,
    pub ready: &'static str,
    pub choose_folder: &'static str,
    pub bad_folder: &'static str,
    pub checking: &'static str,
    pub preparing: &'static str,
    pub running: &'static str,
    pub folder: &'static str,
    pub no_folder: &'static str,
    pub folder_hint: &'static str,
    pub pick_folder: &'static str,
    pub change: &'static str,
    pub choose: &'static str,
    pub checks: &'static str,
    pub check_game: &'static str,
    pub check_gpu: &'static str,
    pub check_shaders: &'static str,
    pub game_missing: &'static str,
    pub gpu_bad: &'static str,
    pub shaders_ok: &'static str,
    pub shaders_unknown: &'static str,
    pub shaders_given_up: &'static str,
    pub prepare_again: &'static str,
    pub play: &'static str,
    pub stop: &'static str,
    pub status_ready: &'static str,
    pub status_no_game: &'static str,
    pub status_prepare: &'static str,
    pub status_preparing: &'static str,
    pub status_stopping: &'static str,
    pub status_wait_check: &'static str,
    pub status_download: &'static str,
    pub note_stopped: &'static str,
    pub note_battery: &'static str,
    pub note_last_crashed: &'static str,
    pub open_logs: &'static str,
    pub start: &'static str,
    pub skip_intro: &'static str,
    pub skip_intro_hint: &'static str,
    pub memory: &'static str,
    pub minimize_others: &'static str,
    pub minimize_others_hint: &'static str,
    pub aa: &'static str,
    pub nvidia_missing: &'static str,
    pub download_title: &'static str,
    pub no_download: &'static str,
    pub fg: &'static str,
    pub fg_hint: &'static str,
    pub screen: &'static str,
    pub monitor: &'static str,
    pub primary: &'static str,
    pub resolution: &'static str,
    pub resolution_hint: &'static str,
    pub desktop: &'static str,
    pub refresh: &'static str,
    pub refresh_hint: &'static str,
    pub automatic: &'static str,
    pub interface: &'static str,
    pub sound: &'static str,
    pub sound_device: &'static str,
    pub system_default: &'static str,
    pub game_and_saves: &'static str,
    pub advanced: &'static str,
    pub textures: &'static str,
    pub reduced: &'static str,
    pub reduced_hint: &'static str,
    pub full: &'static str,
    pub full_hint: &'static str,
    pub recommended: &'static str,
    pub full_warning: &'static str,
    pub locked: &'static str,
    pub cancel: &'static str,
    pub accept: &'static str,
    pub download: &'static str,
    pub play_anyway: &'static str,
    pub prepare: &'static str,
    pub license_dlss: &'static str,
    pub license_reflex: &'static str,
    pub download_failed: &'static str,
    pub close_title: &'static str,
    pub close_text: &'static str,
    pub close: &'static str,
    pub failed_title: &'static str,
    pub game_error: &'static str,
    pub not_started: &'static str,
    pub not_saved: &'static str,
    pub folder_refused: &'static str,
    pub disk_title: &'static str,
    pub cache_title: &'static str,
    pub cache_text: &'static str,
    pub no_window: &'static str,
    pub version: &'static str,
    pub version_untested: &'static str,
    pub gb: &'static str,
    pub percent: &'static str,
    pub minute_left: &'static str,
    pub minutes_left: &'static str,
    pub aa_dlss: &'static str,
    pub aa_fsr: &'static str,
    pub aa_xess: &'static str,
    pub aa_taa: &'static str,
    pub aa_none: &'static str,
    pub aa_none_hint: &'static str,
    pub fg_off: &'static str,
    pub without_both: &'static str,
    pub without_dlss: &'static str,
    pub without_fg: &'static str,
    pub dlss_and_fg: &'static str,
    pub its_licence: &'static str,
    pub its_licences: &'static str,
    pub download_text: &'static str,
    pub low_disk: &'static str,
    pub versions_differ: &'static str,
    pub stale_never: &'static str,
    pub stale_card: &'static str,
    pub stale_driver: &'static str,
    pub stale_updated: &'static str,
    pub not_found: &'static str,
    pub not_found_in_archive: &'static str,
    pub bad_archive: &'static str,
    pub other_game: &'static str,
    pub other_version: &'static str,
    pub bad_param: &'static str,
    pub no_executable: &'static str,
    pub encrypted: &'static str,
    pub no_module: &'static str,
    pub unusable: &'static str,
    pub missing_data: &'static str,
    pub status_files: &'static str,
    pub status_gpu: &'static str,
    pub status_memory: &'static str,
    pub status_cpu: &'static str,
    pub status_open: &'static str,
    pub status_reserve: &'static str,
    pub status_no_gpu: &'static str,
    pub code: &'static str,
    pub code_only: &'static str,
    pub code_errors: &'static str,
    pub cause_status: &'static str,
    pub cause_stalled: &'static str,
    pub cause_stuck: &'static str,
    pub cause_compiler: &'static str,
    pub cause_disk: &'static str,
    pub cause_unwritable: &'static str,
    pub cause_start: &'static str,
    pub cause_record: &'static str,
    pub play_unprepared: &'static str,
    pub language: &'static str,
    pub launcher_language: &'static str,
    pub launcher_language_hint: &'static str,
    pub language_automatic: &'static str,
    pub preset: &'static str,
    pub preset_hint: &'static str,
    pub preset_custom: &'static str,
    /// The quality presets' names (`options::PRESETS`).
    pub presets: [&'static str; 4],
    pub settings: [SettingText; crate::options::COUNT],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    English,
    Spanish,
    French,
    German,
}

impl Language {
    /// In the order they are offered.
    pub const ALL: [Language; 4] = [Language::Spanish, Language::English, Language::French, Language::German];

    /// Its own name for itself.
    pub fn name(self) -> &'static str {
        match self {
            Language::English => "English",
            Language::Spanish => "Español",
            Language::French => "Français",
            Language::German => "Deutsch",
        }
    }

    /// As the launcher's options file keeps it.
    pub fn code(self) -> &'static str {
        match self {
            Language::English => "en",
            Language::Spanish => "es",
            Language::French => "fr",
            Language::German => "de",
        }
    }

    pub fn from_code(code: &str) -> Option<Language> {
        Language::ALL.into_iter().find(|l| l.code() == code)
    }

    /// The one for a Windows language id (the primary language in its low 10 bits): English where
    /// there is none for it.
    pub fn of_windows(id: u16) -> Language {
        match id & 0x3ff {
            0x0a => Language::Spanish,
            0x0c => Language::French,
            0x07 => Language::German,
            _ => Language::English,
        }
    }

    pub fn texts(self) -> &'static Texts {
        match self {
            Language::English => &en::EN,
            Language::Spanish => &es::ES,
            Language::French => &fr::FR,
            Language::German => &de::DE,
        }
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

/// The language chosen (`code`, as the options file has it), else Windows'.
pub fn choose(code: &str) {
    set(Language::from_code(code).unwrap_or_else(|| Language::of_windows(launcher_core::sys::display_language())));
}

pub fn set(l: Language) {
    CURRENT.store(l as u8, Relaxed);
}

/// The current language's texts.
pub fn t() -> &'static Texts {
    let at = CURRENT.load(Relaxed);
    Language::ALL.into_iter().find(|&l| l as u8 == at).unwrap_or(Language::English).texts()
}

/// `text` with each `{name}` replaced.
fn fill(text: &str, with: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(text.len() + 32);
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('{') {
        out.push_str(before);
        let (name, after) = after.split_once('}').unwrap_or((after, ""));
        out.push_str(with.iter().find(|(n, _)| *n == name).map_or("", |(_, v)| v));
        rest = after;
    }
    out.push_str(rest);
    out
}

pub fn version(v: &str, tested: bool) -> String {
    fill(if tested { t().version } else { t().version_untested }, &[("v", v)])
}

pub fn percent(part: f32) -> String {
    fill(t().percent, &[("n", &format!("{:.0}", part * 100.0))])
}

/// Gigabytes, from a number already written.
pub fn gb(n: &str) -> String {
    fill(t().gb, &[("n", n)])
}

pub fn preparing(part: f32, minutes: Option<u64>) -> String {
    let left = match minutes {
        Some(1) => format!(" {}", t().minute_left),
        Some(m) => format!(" {}", fill(t().minutes_left, &[("m", &m.to_string())])),
        None => String::new(),
    };
    format!("{}: {}.{left} {}", t().preparing, percent(part), t().status_preparing)
}

/// An anti-aliasing's name and what it is.
pub fn anti_aliasing(a: AntiAliasing) -> (&'static str, &'static str) {
    match a {
        AntiAliasing::Dlss => ("DLSS", t().aa_dlss),
        AntiAliasing::Fsr => ("FSR", t().aa_fsr),
        AntiAliasing::Xess => ("XeSS", t().aa_xess),
        AntiAliasing::Taa => ("TAA", t().aa_taa),
        AntiAliasing::Off => (t().aa_none, t().aa_none_hint),
    }
}

pub fn frame_generation(f: FrameGeneration) -> &'static str {
    match f {
        FrameGeneration::Off => t().fg_off,
        FrameGeneration::Nvidia => "NVIDIA (DLSS)",
        FrameGeneration::Amd => "AMD (FSR)",
    }
}

/// What is used when NVIDIA's files are not downloaded.
pub fn without_nvidia(dlss: bool, frame_generation: bool) -> &'static str {
    match (dlss, frame_generation) {
        (true, true) => t().without_both,
        (true, false) => t().without_dlss,
        _ => t().without_fg,
    }
}

/// The offer of NVIDIA's files; `after`: what comes with the answer.
pub fn download_text(frame_generation: bool, mb: u64, licences: usize, after: &str) -> String {
    let what = if frame_generation { t().dlss_and_fg } else { "DLSS" };
    let licences = if licences > 1 { t().its_licences } else { t().its_licence };
    let text = fill(t().download_text, &[("what", what), ("mb", &mb.to_string()), ("licences", licences)]);
    if after.is_empty() { text } else { format!("{text}\n\n{after}") }
}

pub fn low_disk(free: u64) -> String {
    fill(t().low_disk, &[("free", &gb(&format!("{:.1}", free as f64 / (1u64 << 30) as f64)))])
}

pub fn versions_differ(game: &str) -> String {
    fill(t().versions_differ, &[("game", game), ("own", env!("CARGO_PKG_VERSION"))])
}

pub fn stale(s: Stale) -> &'static str {
    match s {
        Stale::Never => t().stale_never,
        Stale::Card => t().stale_card,
        Stale::Driver => t().stale_driver,
        Stale::Updated => t().stale_updated,
    }
}

/// What a game folder lacks (`Problem`'s own text is English).
pub fn problem(p: &Problem) -> String {
    let t = t();
    match p {
        Problem::NotFound => t.not_found.into(),
        Problem::NotFoundInArchive => t.not_found_in_archive.into(),
        Problem::Archive(e) => fill(t.bad_archive, &[("e", &e.to_string())]),
        Problem::OtherGame(id) => fill(t.other_game, &[("id", id)]),
        Problem::Version(v) => fill(t.other_version, &[("v", v), ("need", VERSION)]),
        Problem::Param(e) => fill(t.bad_param, &[("e", &e.to_string())]),
        Problem::NoExecutable => t.no_executable.into(),
        Problem::Encrypted => fill(t.encrypted, &[("file", "eboot.bin")]),
        Problem::NoModule(m) => fill(t.no_module, &[("file", m)]),
        Problem::EncryptedModule(m) => fill(t.encrypted, &[("file", m)]),
        Problem::Unusable(file, e) => fill(t.unusable, &[("file", file), ("e", &e.to_string())]),
        Problem::MissingData(d) => fill(t.missing_data, &[("d", d)]),
    }
}

/// What an exit status of the game means, when it tells.
fn status(code: i32) -> Option<&'static str> {
    Some(match code {
        3 => t().status_files,
        5 => t().status_gpu,
        7 => t().status_memory,
        8 => t().status_cpu,
        9 => t().status_open,
        10 => t().status_reserve,
        11 => t().status_no_gpu,
        _ => return None,
    })
}

/// The message after the game ended with an error: what it means or its last error lines.
pub fn game_error(code: i32, errors: &[String]) -> String {
    let with = |text| fill(text, &[("c", &code_text(code))]);
    match status(code) {
        Some(s) => format!("{s}\n\n{}", with(t().code)),
        None if errors.is_empty() => with(t().code_only),
        None => format!("{}\n\n{}", with(t().code_errors), errors.join("\n")),
    }
}

/// Why the shaders could not be prepared, and what can be done now.
pub fn failed(c: &Cause) -> String {
    let t = t();
    let why = match c {
        Cause::Status(code) => status(*code).map_or_else(|| fill(t.cause_status, &[("c", &code_text(*code))]), str::to_string),
        Cause::Stalled => t.cause_stalled.into(),
        Cause::Stuck => return t.cause_stuck.into(),
        Cause::Compiler => t.cause_compiler.into(),
        Cause::DiskFull => t.cause_disk.into(),
        Cause::Unwritable => t.cause_unwritable.into(),
        Cause::Start(e) => fill(t.cause_start, &[("e", &e.to_string())]),
        Cause::Record => t.cause_record.into(),
    };
    format!("{why}\n\n{}", t.play_unprepared)
}

#[cfg(test)]
impl Texts {
    /// Every text with its name, but the settings' and presets'.
    fn all(&self) -> Vec<(&'static str, &'static str)> {
        vec![
            ("based_on", self.based_on),
            ("nav_play", self.nav_play),
            ("nav_settings", self.nav_settings),
            ("nav_graphics", self.nav_graphics),
            ("ready", self.ready),
            ("choose_folder", self.choose_folder),
            ("bad_folder", self.bad_folder),
            ("checking", self.checking),
            ("preparing", self.preparing),
            ("running", self.running),
            ("folder", self.folder),
            ("no_folder", self.no_folder),
            ("folder_hint", self.folder_hint),
            ("pick_folder", self.pick_folder),
            ("change", self.change),
            ("choose", self.choose),
            ("checks", self.checks),
            ("check_game", self.check_game),
            ("check_gpu", self.check_gpu),
            ("check_shaders", self.check_shaders),
            ("game_missing", self.game_missing),
            ("gpu_bad", self.gpu_bad),
            ("shaders_ok", self.shaders_ok),
            ("shaders_unknown", self.shaders_unknown),
            ("shaders_given_up", self.shaders_given_up),
            ("prepare_again", self.prepare_again),
            ("play", self.play),
            ("stop", self.stop),
            ("status_ready", self.status_ready),
            ("status_no_game", self.status_no_game),
            ("status_prepare", self.status_prepare),
            ("status_preparing", self.status_preparing),
            ("status_stopping", self.status_stopping),
            ("status_wait_check", self.status_wait_check),
            ("status_download", self.status_download),
            ("note_stopped", self.note_stopped),
            ("note_battery", self.note_battery),
            ("note_last_crashed", self.note_last_crashed),
            ("open_logs", self.open_logs),
            ("start", self.start),
            ("skip_intro", self.skip_intro),
            ("skip_intro_hint", self.skip_intro_hint),
            ("memory", self.memory),
            ("minimize_others", self.minimize_others),
            ("minimize_others_hint", self.minimize_others_hint),
            ("aa", self.aa),
            ("nvidia_missing", self.nvidia_missing),
            ("download_title", self.download_title),
            ("no_download", self.no_download),
            ("fg", self.fg),
            ("fg_hint", self.fg_hint),
            ("screen", self.screen),
            ("monitor", self.monitor),
            ("primary", self.primary),
            ("resolution", self.resolution),
            ("resolution_hint", self.resolution_hint),
            ("desktop", self.desktop),
            ("refresh", self.refresh),
            ("refresh_hint", self.refresh_hint),
            ("automatic", self.automatic),
            ("interface", self.interface),
            ("sound", self.sound),
            ("sound_device", self.sound_device),
            ("system_default", self.system_default),
            ("game_and_saves", self.game_and_saves),
            ("advanced", self.advanced),
            ("textures", self.textures),
            ("reduced", self.reduced),
            ("reduced_hint", self.reduced_hint),
            ("full", self.full),
            ("full_hint", self.full_hint),
            ("recommended", self.recommended),
            ("full_warning", self.full_warning),
            ("locked", self.locked),
            ("cancel", self.cancel),
            ("accept", self.accept),
            ("download", self.download),
            ("play_anyway", self.play_anyway),
            ("prepare", self.prepare),
            ("license_dlss", self.license_dlss),
            ("license_reflex", self.license_reflex),
            ("download_failed", self.download_failed),
            ("close_title", self.close_title),
            ("close_text", self.close_text),
            ("close", self.close),
            ("failed_title", self.failed_title),
            ("game_error", self.game_error),
            ("not_started", self.not_started),
            ("not_saved", self.not_saved),
            ("folder_refused", self.folder_refused),
            ("disk_title", self.disk_title),
            ("cache_title", self.cache_title),
            ("cache_text", self.cache_text),
            ("no_window", self.no_window),
            ("version", self.version),
            ("version_untested", self.version_untested),
            ("gb", self.gb),
            ("percent", self.percent),
            ("minute_left", self.minute_left),
            ("minutes_left", self.minutes_left),
            ("aa_dlss", self.aa_dlss),
            ("aa_fsr", self.aa_fsr),
            ("aa_xess", self.aa_xess),
            ("aa_taa", self.aa_taa),
            ("aa_none", self.aa_none),
            ("aa_none_hint", self.aa_none_hint),
            ("fg_off", self.fg_off),
            ("without_both", self.without_both),
            ("without_dlss", self.without_dlss),
            ("without_fg", self.without_fg),
            ("dlss_and_fg", self.dlss_and_fg),
            ("its_licence", self.its_licence),
            ("its_licences", self.its_licences),
            ("download_text", self.download_text),
            ("low_disk", self.low_disk),
            ("versions_differ", self.versions_differ),
            ("stale_never", self.stale_never),
            ("stale_card", self.stale_card),
            ("stale_driver", self.stale_driver),
            ("stale_updated", self.stale_updated),
            ("not_found", self.not_found),
            ("not_found_in_archive", self.not_found_in_archive),
            ("bad_archive", self.bad_archive),
            ("other_game", self.other_game),
            ("other_version", self.other_version),
            ("bad_param", self.bad_param),
            ("no_executable", self.no_executable),
            ("encrypted", self.encrypted),
            ("no_module", self.no_module),
            ("unusable", self.unusable),
            ("missing_data", self.missing_data),
            ("status_files", self.status_files),
            ("status_gpu", self.status_gpu),
            ("status_memory", self.status_memory),
            ("status_cpu", self.status_cpu),
            ("status_open", self.status_open),
            ("status_reserve", self.status_reserve),
            ("status_no_gpu", self.status_no_gpu),
            ("code", self.code),
            ("code_only", self.code_only),
            ("code_errors", self.code_errors),
            ("cause_status", self.cause_status),
            ("cause_stalled", self.cause_stalled),
            ("cause_stuck", self.cause_stuck),
            ("cause_compiler", self.cause_compiler),
            ("cause_disk", self.cause_disk),
            ("cause_unwritable", self.cause_unwritable),
            ("cause_start", self.cause_start),
            ("cause_record", self.cause_record),
            ("play_unprepared", self.play_unprepared),
            ("language", self.language),
            ("launcher_language", self.launcher_language),
            ("launcher_language_hint", self.launcher_language_hint),
            ("language_automatic", self.language_automatic),
            ("preset", self.preset),
            ("preset_hint", self.preset_hint),
            ("preset_custom", self.preset_custom),
        ]
    }
}

#[cfg(test)]
mod tests;
