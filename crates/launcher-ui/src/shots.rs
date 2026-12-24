//! `--shots <folder>`: a picture of each of the window's states on made-up data, at 100 and
//! 150 %, for its review and the README. Nothing of the player's is read.

use crate::CLIENT;
use crate::pages::{Page, Place};
use crate::texts;
use crate::options;
use crate::view::{Dialog, Game, Gpu, List, Program, Shaders, View};
use eframe::egui::{self, ViewportCommand};
use launcher_core::settings::AntiAliasing::{Dlss, Fsr, Off, Taa, Xess};
use launcher_core::settings::FrameGeneration;
use std::path::PathBuf;

pub struct Shots {
    dir: PathBuf,
    list: Vec<(&'static str, f32, View, Place)>,
    at: usize,
    /// Frames drawn since the state was put up (the window's new size takes some), and when that
    /// was (a dialog fades in).
    frames: u32,
    since: std::time::Instant,
}

fn ready() -> View {
    View {
        folder: Some(r"D:\Juegos\Demon's Souls\PPSA01341-app0".into()),
        game: Game::Ready { version: "01.007.000".into(), tested: true },
        gpu: Gpu::Ready("NVIDIA GeForce RTX 5060 Ti, 8 GB".into()),
        shaders: Shaders::Ready,
        anti_aliasing: Dlss,
        anti_aliasing_offered: vec![Dlss, Fsr, Xess, Taa, Off],
        dlss_missing: false,
        frame_generation: FrameGeneration::Nvidia,
        frame_generation_offered: vec![FrameGeneration::Off, FrameGeneration::Nvidia, FrameGeneration::Amd],
        frame_generation_missing: false,
        full_textures: false,
        skip_intro: true,
        settings: options::SETTINGS.iter().map(|s| s.default).collect(),
        monitor: List { names: vec![texts::PRIMARY.into(), "MAG 274Q X24".into()], chosen: 0 },
        resolution: List { names: std::iter::once(texts::DESKTOP.to_string()).chain((0..24).map(|i| format!("{} x {}", 2560 - 64 * i, 1440 - 36 * i))).collect(), chosen: 0 },
        refresh: List { names: vec![texts::AUTOMATIC.into(), "240 Hz".into(), "120 Hz".into(), "60 Hz".into()], chosen: 0 },
        sound: List { names: vec![texts::SYSTEM_DEFAULT.into(), "Auriculares (Sound Blaster Z)".into()], chosen: 0 },
        more_frames: true,
        full_recommended: false,
        close_programs: false,
        programs: Some(Vec::new()),
        closing_programs: false,
        running: false,
        download: None,
        note: None,
        dialog: None,
    }
}

fn programs() -> Vec<Program> {
    [("Firefox", Some(655), true), ("Discord", Some(212), true), ("Steam", Some(97), false), ("Spotify", None, true)].map(|(n, mib, chosen)| Program { name: n.into(), mib, chosen }).into()
}

impl Shots {
    pub fn new(dir: PathBuf) -> Shots {
        let play = Place { page: Page::Play, advanced: false };
        let settings = Place { page: Page::Settings, advanced: false };
        let graphics = Place { page: Page::Graphics, advanced: false };
        let advanced = Place { page: Page::Graphics, advanced: true };
        let pending = || Shaders::Pending("Se prepararán al pulsar Jugar");
        let ask = |title: &str, text: String, links, accept| Some(Dialog { title: title.into(), text, links, accept, cancel: Some(texts::CANCEL) });
        let licences = || vec![(texts::LICENSE_DLSS.to_string(), ""), (texts::LICENSE_REFLEX.to_string(), "")];
        let list = vec![
            ("1-jugar", 1.0, ready(), play.clone()),
            ("2-sin-carpeta", 1.0, View { folder: None, game: Game::None, shaders: Shaders::Unknown, ..ready() }, play.clone()),
            ("3-preparando", 1.0, View { shaders: Shaders::Preparing { part: 0.42, minutes: Some(12), stopping: false }, ..ready() }, play.clone()),
            ("4-sin-preparar", 1.0, View { shaders: Shaders::GivenUp, ..ready() }, play.clone()),
            ("5-graficos", 1.0, ready(), advanced.clone()),
            ("6-completas", 1.0, View { full_textures: true, ..ready() }, advanced.clone()),
            ("7-activar", 1.0, View { frame_generation: FrameGeneration::Off, dialog: ask(texts::FG_TITLE_ON, texts::FG_CONFIRM.into(), Vec::new(), texts::TURN_ON), ..ready() }, graphics.clone()),
            ("8-descargar", 1.0, View { frame_generation: FrameGeneration::Off, dialog: ask(texts::DOWNLOAD_TITLE, texts::download_text(true, 67, 2, texts::DOWNLOAD_THEN_SHADERS), licences(), texts::DOWNLOAD), ..ready() }, graphics),
            ("13-taa", 1.0, View { anti_aliasing: Taa, anti_aliasing_offered: vec![Fsr, Xess, Taa, Off], frame_generation: FrameGeneration::Amd, frame_generation_offered: vec![FrameGeneration::Off, FrameGeneration::Amd], ..ready() }, advanced.clone()),
            ("14-falta-dlss", 1.0, View { dlss_missing: true, frame_generation_missing: true, ..ready() }, advanced.clone()),
            ("15-descargar-dlss", 1.0, View { dialog: Some(Dialog { title: texts::DOWNLOAD_TITLE.into(), text: texts::download_text(true, 67, 2, texts::without_nvidia(true, true)), links: licences(), accept: texts::DOWNLOAD, cancel: Some(texts::NO_DOWNLOAD) }), ..ready() }, play.clone()),
            ("9-descargando", 1.0, View { download: Some(0.6), shaders: pending(), ..ready() }, advanced.clone()),
            ("10-error", 1.0, View { dialog: ask(texts::GAME_ERROR, texts::game_error(5, &[]), Vec::new(), texts::OPEN_LOGS), ..ready() }, play.clone()),
            ("11-jugar-150", 1.5, ready(), play),
            ("12-graficos-150", 1.5, ready(), advanced),
            ("16-ajustes", 1.0, ready(), settings.clone()),
            ("18-programas", 1.0, View { close_programs: true, programs: Some(programs()), ..ready() }, settings.clone()),
            ("17-ajustes-en-juego", 1.0, View { skip_intro: false, running: true, ..ready() }, settings),
        ];
        Shots { dir, list, at: 0, frames: 0, since: std::time::Instant::now() }
    }

    /// The state to draw now; None: all are done and the window closes.
    pub fn step(&mut self, ctx: &egui::Context) -> Option<(View, Place)> {
        let shot = ctx.input(|i| i.events.iter().find_map(|e| if let egui::Event::Screenshot { image, .. } = e { Some(image.clone()) } else { None }));
        if let (Some(img), Some((name, ..))) = (shot, self.list.get(self.at)) {
            let _ = std::fs::create_dir_all(&self.dir);
            let _ = image::save_buffer(self.dir.join(format!("{name}.png")), img.as_raw(), img.size[0] as u32, img.size[1] as u32, image::ColorType::Rgba8);
            self.at += 1;
            self.frames = 0;
        }
        let Some((_, scale, view, place)) = self.list.get(self.at) else {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return None;
        };
        ctx.request_repaint();
        match self.frames {
            0 => {
                self.since = std::time::Instant::now();
                ctx.set_pixels_per_point(*scale);
            }
            2 => ctx.send_viewport_cmd(ViewportCommand::InnerSize(CLIENT.into())),
            // (Held at the frame before until the half second is over.)
            29 if self.since.elapsed().as_millis() < 500 => self.frames -= 1,
            30 => ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default())),
            _ => {}
        }
        self.frames += 1;
        Some((view.clone(), place.clone()))
    }
}
