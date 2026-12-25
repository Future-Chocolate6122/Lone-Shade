//! LoneShade: the launcher (docs/launcher-prompt.md). Three pages: Play, with the game folder and
//! what it needs, Settings, with the start's movies, and Graphics, with Frame Generation and the textures. `engine` does the work,
//! `pages` draws it, `view` is what passes between them.
//!
//! `--shots <folder> [es|en|fr|de]` writes a picture of each state on made-up data and ends.

#![windows_subsystem = "windows"]

mod engine;
mod options;
mod pages;
mod shots;
mod texts;
mod theme;
mod view;
mod widgets;

use eframe::{egui, egui_wgpu, wgpu};
use launcher_core::shell;
use pages::{Page, Place};
use std::sync::Arc;
use theme::{SIDE, TEXT_2};

pub const CLIENT: [f32; 2] = [1180.0, 760.0];

enum Source {
    Engine(Box<engine::Engine>),
    Shots(shots::Shots),
}

struct App {
    source: Source,
    place: Place,
    art: pages::Art,
}

impl App {
    fn new(cc: &eframe::CreationContext, shots: Option<shots::Shots>) -> App {
        theme::install(&cc.egui_ctx);
        let window = window_handle(cc);
        dark_caption(window);
        shell::own_icon(window as _);
        let picture = image::load_from_memory(include_bytes!("../banner.jpg")).expect("the banner built into the program").into_rgb8();
        let picture = egui::ColorImage::from_rgb([picture.width() as usize, picture.height() as usize], &picture);
        let banner = cc.egui_ctx.load_texture("banner", picture, egui::TextureOptions::LINEAR);
        // (Twice its size in the side bar, smoothly reduced: crisp at 100 to 200 %.)
        let logo = image::load_from_memory(include_bytes!("../../../assets/lone-shade-logo.png")).expect("the logo built into the program");
        let logo = logo.resize(2 * pages::LOGO as u32, 2 * pages::LOGO as u32, image::imageops::FilterType::Lanczos3).into_rgba8();
        let logo = egui::ColorImage::from_rgba_unmultiplied([logo.width() as usize, logo.height() as usize], &logo);
        let logo = cc.egui_ctx.load_texture("logo", logo, egui::TextureOptions::LINEAR);
        let source = match shots {
            Some(s) => Source::Shots(s),
            None => {
                let ctx = cc.egui_ctx.clone();
                Source::Engine(Box::new(engine::Engine::new(Arc::new(move || ctx.request_repaint()), window)))
            }
        };
        App { source, place: Place { page: Page::Play, advanced: false }, art: pages::Art { banner, logo } }
    }
}

fn window_handle(cc: &eframe::CreationContext) -> usize {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match cc.window_handle().map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Win32(h)) => h.hwnd.get() as usize,
        _ => 0,
    }
}

/// Windows' title bar in the side bar's colour (Windows 11; older ones keep their own).
fn dark_caption(window: usize) {
    use windows_sys::Win32::Graphics::Dwm::{DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
    let colour = |c: egui::Color32| u32::from_le_bytes([c.r(), c.g(), c.b(), 0]);
    for (what, value) in [(DWMWA_USE_IMMERSIVE_DARK_MODE, 1), (DWMWA_CAPTION_COLOR, colour(SIDE)), (DWMWA_TEXT_COLOR, colour(TEXT_2))] {
        // SAFETY: the window is this program's and alive; each attribute is four bytes.
        unsafe { DwmSetWindowAttribute(window as _, what as u32, (&raw const value).cast(), 4) };
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        match &mut self.source {
            Source::Shots(s) => {
                if let Some((view, mut place)) = s.step(ctx) {
                    pages::draw(ctx, &view, &mut place, &self.art);
                }
            }
            Source::Engine(e) => {
                if let Some(again) = e.tick() {
                    ctx.request_repaint_after(again);
                }
                if ctx.input(|i| i.viewport().close_requested()) && !e.may_close() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                }
                for a in pages::draw(ctx, &e.view(), &mut self.place, &self.art) {
                    e.act(a);
                    // (Drawn again with what it changed.)
                    ctx.request_repaint();
                }
                if e.closed() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
    }
}

fn main() {
    // (Windows' language until the options file is read; a third argument sets the pictures'.)
    let mut args = std::env::args().skip(1);
    let shots = match (args.next().as_deref(), args.next()) {
        (Some("--shots"), Some(dir)) => {
            texts::choose(&args.next().unwrap_or_default());
            Some(shots::Shots::new(dir.into()))
        }
        _ => {
            texts::choose("");
            None
        }
    };
    // One launcher at a time (two could prepare the shaders twice): a second start brings the
    // first one to the front. (`DS_SECOND_LAUNCHER=1`: a test beside the player's.)
    if shots.is_none() && std::env::var_os("DS_SECOND_LAUNCHER").is_none() && !shell::first_instance("LoneShade") {
        if let Some(w) = shell::find_window(texts::APP) {
            shell::bring_back(w);
        }
        return;
    }
    let viewport = egui::ViewportBuilder::default().with_title(texts::APP).with_inner_size(CLIENT).with_min_inner_size([940.0, 620.0])
        // (None of egui's: the program's own is set when the window is made, `shell::own_icon`.)
        .with_icon(egui::IconData::default());
    // (DirectX 12, which Windows 10 and 11 have: with OpenGL the window stayed white on the test
    // PC, an RTX 5060 Ti.)
    let mut setup = egui_wgpu::WgpuSetupCreateNew { instance_descriptor: wgpu::InstanceDescriptor { backends: wgpu::Backends::DX12, ..Default::default() }, power_preference: wgpu::PowerPreference::LowPower, ..Default::default() };
    // (Video memory in blocks of 8 MiB, not of 256: the window kept 382 MiB of the card through
    // the whole game, minimized and with the game short of memory, 2026-12-25.)
    let device = setup.device_descriptor.clone();
    setup.device_descriptor = std::sync::Arc::new(move |a| wgpu::DeviceDescriptor { memory_hints: wgpu::MemoryHints::MemoryUsage, ..device(a) });
    let wgpu_options = egui_wgpu::WgpuConfiguration { wgpu_setup: setup.into(), ..Default::default() };
    let options = eframe::NativeOptions { viewport, centered: true, renderer: eframe::Renderer::Wgpu, wgpu_options, ..Default::default() };
    if let Err(e) = eframe::run_native("LoneShade", options, Box::new(|cc| Ok(Box::new(App::new(cc, shots))))) {
        shell::error_box(texts::APP, &format!("{}\n\n{e}", texts::t().no_window));
    }
}
