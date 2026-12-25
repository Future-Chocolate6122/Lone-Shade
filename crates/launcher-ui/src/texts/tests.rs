use super::*;
use crate::options::SETTINGS;
use crate::theme;
use eframe::egui::{self, FontId};

/// The `{name}`s in a text, sorted.
fn names(text: &str) -> Vec<&str> {
    let mut v: Vec<&str> = text.split('{').skip(1).filter_map(|p| p.split_once('}')).map(|(n, _)| n).collect();
    v.sort_unstable();
    v
}

#[test]
fn every_language_says_the_same_things() {
    let es = Language::Spanish.texts();
    for l in Language::ALL {
        let x = l.texts();
        for ((name, a), (_, b)) in es.all().into_iter().zip(x.all()) {
            assert!(!b.trim().is_empty(), "{l:?} {name}");
            assert_eq!(names(a), names(b), "{l:?} {name}");
        }
        for (i, s) in SETTINGS.iter().enumerate() {
            assert_eq!(x.settings[i].id, s.id, "{l:?}");
            assert_eq!(x.settings[i].values.len(), s.values, "{l:?} {}", s.id);
            assert_eq!(x.settings[i].hint.is_empty(), es.settings[i].hint.is_empty(), "{l:?} {}", s.id);
        }
    }
}

#[test]
fn windows_language() {
    for (id, l) in [(0x0c0a, Language::Spanish), (0x080a, Language::Spanish), (0x040c, Language::French), (0x0c0c, Language::French), (0x0407, Language::German), (0x0c07, Language::German), (0x0409, Language::English), (0x0411, Language::English)] {
        assert_eq!(Language::of_windows(id), l, "{id:#x}");
    }
    for l in Language::ALL {
        assert_eq!(Language::from_code(l.code()), Some(l));
    }
    assert_eq!(Language::from_code(""), None);
}

#[test]
fn filled() {
    assert_eq!(fill("a {x} b {y}{x}", &[("x", "1"), ("y", "{x}")]), "a 1 b {x}1");
}

/// The texts of a fixed place fit it at the window's own size, in every language.
#[test]
fn they_fit() {
    let ctx = egui::Context::default();
    theme::install(&ctx);
    let mut bad = Vec::new();
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        let mut fits = |l: Language, what: &str, text: &str, font: FontId, room: f32| {
            let w = ctx.fonts(|f| f.layout_no_wrap(text.to_string(), font, egui::Color32::WHITE).size().x);
            if w > room {
                bad.push(format!("{l:?} {what}: {w:.0} of {room} for {text:?}"));
            }
        };
        for l in Language::ALL {
            let x = l.texts();
            // (A list's button: 220 wide, its arrow at the right.)
            for s in &x.settings {
                for v in s.values {
                    fits(l, s.id, v, theme::text(15.0), 172.0);
                }
                fits(l, s.id, s.label, theme::text(15.0), 560.0);
                fits(l, s.id, s.hint, theme::text(13.0), 600.0);
            }
            for v in x.presets.into_iter().chain([x.preset_custom, x.primary, x.desktop, x.automatic, x.system_default, x.language_automatic, x.fg_off]) {
                fits(l, "list", v, theme::text(15.0), 172.0);
            }
            for h in [x.preset_hint, x.resolution_hint, x.refresh_hint, x.launcher_language_hint] {
                fits(l, "hint", h, theme::text(13.0), 600.0);
            }
            fits(l, "aa_none", x.aa_none, theme::text(15.0), 140.0);
            for n in [x.nav_play, x.nav_settings, x.nav_graphics, x.open_logs] {
                fits(l, "nav", n, theme::text(15.0), 145.0);
            }
            fits(l, "based_on", &format!("v{} · {}", env!("CARGO_PKG_VERSION"), x.based_on), theme::text(11.5), 152.0);
            for c in [x.check_game, x.check_gpu, x.check_shaders] {
                fits(l, "check", c, theme::text(14.5), 130.0);
            }
            for s in [x.stale_never, x.stale_card, x.stale_driver, x.stale_updated, x.shaders_given_up, x.shaders_unknown, x.gpu_bad] {
                fits(l, "state", s, theme::text(14.5), 660.0);
            }
            fits(l, "play", x.play, theme::title(20.0), 180.0);
            for h in [x.reduced_hint, x.full_hint] {
                fits(l, "choice", h, theme::text(13.5), 350.0);
            }
            // (The bottom line, beside Play.)
            for n in [x.status_no_game, x.status_prepare, x.status_wait_check, x.note_stopped, x.note_battery, x.without_both, x.without_fg] {
                fits(l, "note", n, theme::text(14.0), 670.0);
            }
        }
    });
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
