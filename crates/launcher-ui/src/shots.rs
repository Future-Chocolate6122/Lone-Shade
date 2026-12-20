//! `--shots <folder>`: a picture of each of the mockup's states, for its review.

use crate::{CLIENT, Page, Shaders, State};
use eframe::egui::{self, ViewportCommand};
use std::path::PathBuf;

pub struct Shots {
    dir: PathBuf,
    list: Vec<(&'static str, f32, State)>,
    at: usize,
    /// Frames drawn since the state was put up (the window's new size takes some).
    frames: u32,
}

impl Shots {
    pub fn new(dir: PathBuf) -> Shots {
        let base = State::default();
        let graphics = State { page: Page::Graphics, ..base.clone() };
        let open = State { advanced: true, frame_generation: true, ..graphics.clone() };
        let list = vec![
            ("1-jugar", 1.0, base.clone()),
            ("2-jugar-sin-carpeta", 1.0, State { folder: None, ..base.clone() }),
            ("3-jugar-preparando", 1.0, State { shaders: Shaders::Preparing(0.42), ..base.clone() }),
            ("4-graficos", 1.0, graphics.clone()),
            ("5-graficos-avanzados", 1.0, open.clone()),
            ("6-graficos-completas", 1.0, State { full_textures: true, shaders: Shaders::Pending, ..open.clone() }),
            ("7-graficos-aviso", 1.0, State { asking: true, ..graphics }),
            ("8-jugar-150", 1.5, base),
            ("9-graficos-150", 1.5, open),
        ];
        Shots { dir, list, at: 0, frames: 0 }
    }

    pub fn step(&mut self, ctx: &egui::Context, state: &mut State) {
        let Some((name, scale, st)) = self.list.get(self.at) else {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        };
        *state = st.clone();
        ctx.request_repaint();
        if self.frames == 0 {
            ctx.set_pixels_per_point(*scale);
        }
        if self.frames == 2 {
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(CLIENT.into()));
        }
        self.frames += 1;
        if self.frames == 30 {
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
        }
        let shot = ctx.input(|i| i.events.iter().find_map(|e| if let egui::Event::Screenshot { image, .. } = e { Some(image.clone()) } else { None }));
        if let Some(img) = shot {
            let _ = std::fs::create_dir_all(&self.dir);
            let _ = image::save_buffer(self.dir.join(format!("{name}.png")), img.as_raw(), img.size[0] as u32, img.size[1] as u32, image::ColorType::Rgba8);
            self.at += 1;
            self.frames = 0;
        }
    }
}
