//! regaliant-launcher-ui: the new launcher's mockup (docs/launcher-prompt.md, step 1). Its two
//! pages work on made-up data: nothing is read from or written to the player's files, and Play
//! starts nothing.
//!
//! `--shots <folder>` writes a picture of each state at 100 and 150 % and ends.

#![windows_subsystem = "windows"]

mod shots;
mod texts;
mod theme;
mod widgets;

use eframe::egui::{self, Align, Align2, Layout, Margin, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use std::time::Duration;
use theme::*;
use widgets::{Icon, Kind};

pub const CLIENT: [f32; 2] = [1180.0, 760.0];
/// Cards with less video memory than this get the reduced textures (the game's own limit,
/// `TEX_AUTO_BELOW_MIB`).
const FULL_FROM_MIB: u32 = 11264;

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Play,
    Graphics,
}

#[derive(Clone, Copy, PartialEq)]
enum Shaders {
    Ready,
    Pending,
    Preparing(f32),
}

/// What the pages show: made up in the mockup.
#[derive(Clone)]
struct State {
    page: Page,
    folder: Option<String>,
    gpu: &'static str,
    vram_mib: u32,
    shaders: Shaders,
    frame_generation: bool,
    /// The question before Frame Generation changes is open.
    asking: bool,
    advanced: bool,
    full_textures: bool,
}

impl Default for State {
    fn default() -> State {
        State {
            page: Page::Play,
            folder: Some(r"C:\Juegos\Demon's Souls\PPSA01341-app0".into()),
            gpu: "NVIDIA GeForce RTX 5060 Ti, 8 GB",
            vram_mib: 8151,
            shaders: Shaders::Ready,
            frame_generation: false,
            asking: false,
            advanced: false,
            full_textures: false,
        }
    }
}

impl State {
    fn full_recommended(&self) -> bool {
        self.vram_mib >= FULL_FROM_MIB
    }
}

struct App {
    state: State,
    banner: egui::TextureHandle,
    shots: Option<shots::Shots>,
}

impl App {
    fn new(cc: &eframe::CreationContext, shots: Option<shots::Shots>) -> App {
        theme::install(&cc.egui_ctx);
        dark_caption(cc);
        let picture = image::load_from_memory(include_bytes!("../banner.jpg")).expect("the banner built into the program").into_rgb8();
        let picture = egui::ColorImage::from_rgb([picture.width() as usize, picture.height() as usize], &picture);
        let banner = cc.egui_ctx.load_texture("banner", picture, egui::TextureOptions::LINEAR);
        App { state: State::default(), banner, shots }
    }
}

/// Windows' title bar in the side bar's colour (Windows 11; older ones keep their own).
fn dark_caption(cc: &eframe::CreationContext) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::Graphics::Dwm::{DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
    let Ok(RawWindowHandle::Win32(h)) = cc.window_handle().map(|h| h.as_raw()) else { return };
    let colour = |c: egui::Color32| u32::from_le_bytes([c.r(), c.g(), c.b(), 0]);
    for (what, value) in [(DWMWA_USE_IMMERSIVE_DARK_MODE, 1), (DWMWA_CAPTION_COLOR, colour(SIDE)), (DWMWA_TEXT_COLOR, colour(TEXT_2))] {
        // SAFETY: the window is this program's and alive; each attribute is four bytes.
        unsafe { DwmSetWindowAttribute(h.hwnd.get() as _, what as u32, (&raw const value).cast(), 4) };
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if let Some(s) = &mut self.shots {
            s.step(ctx, &mut self.state);
        } else if let Shaders::Preparing(p) = self.state.shaders {
            // (The mockup's preparation: twenty seconds.)
            let p = p + ctx.input(|i| i.stable_dt).min(0.1) / 20.0;
            self.state.shaders = if p >= 1.0 { Shaders::Ready } else { Shaders::Preparing(p) };
            ctx.request_repaint_after(Duration::from_millis(33));
        }
        let st = &mut self.state;
        side_bar(ctx, st);
        bottom_bar(ctx, st);
        egui::CentralPanel::default().frame(egui::Frame::new().fill(BG)).show(ctx, |ui| {
            header(ui, st, &self.banner);
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                egui::Frame::new().inner_margin(Margin { left: 28, right: 28, top: 8, bottom: 20 }).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    match st.page {
                        Page::Play => play_page(ui, st),
                        Page::Graphics => graphics_page(ui, st),
                    }
                });
            });
        });
        if st.asking {
            ask_frame_generation(ctx, st);
        }
    }
}

fn side_bar(ctx: &egui::Context, st: &mut State) {
    let frame = egui::Frame::new().fill(SIDE).inner_margin(Margin::symmetric(14, 20));
    let panel = egui::SidePanel::left("side").exact_width(236.0).resizable(false).show_separator_line(false).frame(frame).show(ctx, |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            ui.vertical(|ui| {
                ui.label(RichText::new(texts::APP).font(title(23.0)).color(TEXT));
                ui.label(RichText::new(format!("v{} · {}", env!("CARGO_PKG_VERSION"), texts::BASED_ON)).font(text(12.5)).color(TEXT_2));
            });
        });
        ui.add_space(22.0);
        for (page, icon, label) in [(Page::Play, Icon::Play, texts::NAV_PLAY), (Page::Graphics, Icon::Sliders, texts::NAV_GRAPHICS)] {
            if widgets::nav(ui, icon, label, st.page == page).clicked() {
                st.page = page;
            }
        }
    });
    let r = panel.response.rect;
    edge_line(ctx, [r.right_top(), r.right_bottom()]);
}

/// A line between two parts of the window, over the panels and under the dialogs.
fn edge_line(ctx: &egui::Context, ends: [egui::Pos2; 2]) {
    let layer = egui::LayerId::new(egui::Order::Middle, egui::Id::new("edges"));
    ctx.layer_painter(layer).line_segment(ends, stroke(1.0, EDGE));
}

/// A rectangle shaded between its corners' colours (left top, right top, left and right bottom).
fn fade(p: &egui::Painter, r: Rect, colours: [egui::Color32; 4]) {
    let mut m = egui::Mesh::default();
    for (at, c) in [r.left_top(), r.right_top(), r.left_bottom(), r.right_bottom()].into_iter().zip(colours) {
        m.colored_vertex(at, c);
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(1, 2, 3);
    p.add(m);
}

fn header(ui: &mut Ui, st: &State, banner: &egui::TextureHandle) {
    let compact = st.page == Page::Graphics;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), if compact { 150.0 } else { 250.0 }), Sense::hover());
    // The picture covers the header, cut to its shape round its lamps.
    let [w, h] = banner.size().map(|v| v as f32);
    let shape = rect.width() / rect.height();
    let uv = if shape > w / h {
        let part = (w / h) / shape;
        let top = (0.36 - part / 2.0).clamp(0.0, 1.0 - part);
        Rect::from_min_max(pos2(0.0, top), pos2(1.0, top + part))
    } else {
        Rect::from_min_max(pos2(1.0 - shape / (w / h), 0.0), pos2(1.0, 1.0))
    };
    let p = ui.painter_at(rect);
    p.image(banner.id(), rect, uv, egui::Color32::WHITE);
    // Dark under the title, and down into the window's background.
    let clear = egui::Color32::TRANSPARENT;
    let x = egui::lerp(rect.x_range().min..=rect.x_range().max, 0.68);
    fade(&p, Rect::from_min_max(rect.min, pos2(x, rect.bottom())), [BG.gamma_multiply(0.94), clear, BG.gamma_multiply(0.94), clear]);
    fade(&p, Rect::from_min_max(pos2(rect.left(), rect.bottom() - 0.45 * rect.height()), rect.max), [clear, clear, BG, BG]);
    let left = rect.left() + 40.0;
    if compact {
        p.text(pos2(left, rect.center().y), Align2::LEFT_CENTER, texts::NAV_GRAPHICS, title(36.0), TEXT);
        return;
    }
    p.text(pos2(left, rect.center().y - 22.0), Align2::LEFT_CENTER, texts::GAME, title(50.0), TEXT);
    let (label, edge) = match (&st.folder, st.shaders) {
        (None, _) => (texts::CHOOSE_FOLDER, ERROR),
        (_, Shaders::Preparing(_)) => (texts::PREPARING, SOUL),
        _ => (texts::READY, SOUL),
    };
    widgets::pill(&p, pos2(left, rect.center().y + 34.0), label, TEXT, edge);
}

fn play_page(ui: &mut Ui, st: &mut State) {
    widgets::card(ui, texts::FOLDER, |ui| {
        ui.allocate_ui_with_layout(vec2(ui.available_width(), 38.0), Layout::right_to_left(Align::Center), |ui| {
            let busy = matches!(st.shaders, Shaders::Preparing(_));
            let label = if st.folder.is_some() { texts::CHANGE } else { texts::CHOOSE };
            if widgets::button(ui, label, vec2(120.0, 38.0), Kind::Plain, !busy).clicked() {
                // (The mockup: with and without a folder in turn.)
                st.folder = if st.folder.is_some() { None } else { State::default().folder };
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let (shown, colour) = match &st.folder {
                    Some(f) => (f.as_str(), TEXT),
                    None => (texts::NO_FOLDER, TEXT_2),
                };
                ui.add(egui::Label::new(RichText::new(shown).font(text(15.0)).color(colour)).truncate());
            });
        });
        ui.label(RichText::new(texts::FOLDER_HINT).font(text(13.0)).color(TEXT_2));
    });
    ui.add_space(8.0);
    widgets::card(ui, texts::CHECKS, |ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        match st.folder {
            Some(_) => widgets::check_line(ui, Icon::Check, SOUL, texts::CHECK_GAME, texts::GAME_OK),
            None => widgets::check_line(ui, Icon::Cross, ERROR, texts::CHECK_GAME, texts::GAME_MISSING),
        }
        widgets::check_line(ui, Icon::Check, SOUL, texts::CHECK_GPU, st.gpu);
        match st.shaders {
            Shaders::Ready => widgets::check_line(ui, Icon::Check, SOUL, texts::CHECK_SHADERS, texts::SHADERS_OK),
            Shaders::Pending => widgets::check_line(ui, Icon::Info, TEXT_2, texts::CHECK_SHADERS, texts::SHADERS_PENDING),
            Shaders::Preparing(p) => widgets::check_line(ui, Icon::Info, TEXT_2, texts::CHECK_SHADERS, &format!("{}, {:.0} %", texts::PREPARING, p * 100.0)),
        }
    });
}

fn graphics_page(ui: &mut Ui, st: &mut State) {
    // (While the shaders are prepared the settings wait: they decide what is prepared.)
    if matches!(st.shaders, Shaders::Preparing(_)) {
        ui.disable();
    }
    widgets::card(ui, "", |ui| {
        if widgets::switch(ui, st.frame_generation, texts::FG).clicked() {
            st.asking = true;
        }
        ui.add_space(2.0);
        ui.label(RichText::new(texts::FG_HINT).font(text(14.0)).color(TEXT_2));
    });
    ui.add_space(8.0);
    widgets::card(ui, "", |ui| {
        if widgets::fold(ui, texts::ADVANCED, st.advanced).clicked() {
            st.advanced = !st.advanced;
        }
        if !st.advanced {
            return;
        }
        ui.add_space(8.0);
        ui.label(RichText::new(texts::TEXTURES).font(text(15.5)).color(TEXT));
        ui.add_space(2.0);
        let full = st.full_recommended();
        ui.horizontal(|ui| {
            let gap = 16.0;
            ui.spacing_mut().item_spacing.x = gap;
            let width = (ui.available_width() - gap) / 2.0;
            if widgets::choice(ui, width, texts::REDUCED, texts::REDUCED_HINT, (!full).then_some(texts::RECOMMENDED), !st.full_textures).clicked() {
                st.full_textures = false;
            }
            if widgets::choice(ui, width, texts::FULL, texts::FULL_HINT, full.then_some(texts::RECOMMENDED), st.full_textures).clicked() {
                st.full_textures = true;
            }
        });
        if st.full_textures && !full {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
                widgets::icon(ui.painter(), r.center(), Icon::Warning, EMBER);
                ui.add(egui::Label::new(RichText::new(texts::FULL_WARNING).font(text(14.0)).color(TEXT)).wrap());
            });
        }
    });
}

fn bottom_bar(ctx: &egui::Context, st: &mut State) {
    let frame = egui::Frame::new().fill(SIDE).stroke(Stroke::NONE).inner_margin(Margin::symmetric(28, 14));
    let panel = egui::TopBottomPanel::bottom("bottom").exact_height(82.0).show_separator_line(false).frame(frame).show(ctx, |ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let size = vec2(210.0, 54.0);
            if let Shaders::Preparing(p) = st.shaders {
                if widgets::button(ui, texts::STOP, size, Kind::Plain, true).clicked() {
                    st.shaders = Shaders::Pending;
                }
                ui.add_space(16.0);
                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    ui.add_space(8.0);
                    ui.label(RichText::new(format!("{}: {:.0} %. {}", texts::PREPARING, p * 100.0, texts::STATUS_PREPARING)).font(text(14.0)).color(TEXT));
                    ui.add_space(2.0);
                    widgets::progress(ui, ui.available_width(), p);
                });
                return;
            }
            let ok = st.folder.is_some();
            if widgets::button(ui, texts::PLAY, size, Kind::Main, ok).clicked() && st.shaders == Shaders::Pending {
                st.shaders = Shaders::Preparing(0.0);
            }
            let status = match (ok, st.shaders) {
                (false, _) => texts::STATUS_NO_GAME,
                (true, Shaders::Pending) => texts::STATUS_PREPARE,
                _ => texts::STATUS_READY,
            };
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.label(RichText::new(status).font(text(14.0)).color(TEXT_2));
            });
        });
    });
    let r = panel.response.rect;
    edge_line(ctx, [r.left_top(), r.right_top()]);
}

fn ask_frame_generation(ctx: &egui::Context, st: &mut State) {
    let turn_on = !st.frame_generation;
    let frame = egui::Frame::new().fill(CARD).stroke(stroke(1.0, EDGE)).corner_radius(10).inner_margin(Margin::same(26));
    let modal = egui::Modal::new(egui::Id::new("ask-fg")).backdrop_color(egui::Color32::from_black_alpha(170)).frame(frame).show(ctx, |ui| {
        ui.set_width(440.0);
        ui.label(RichText::new(if turn_on { texts::FG_TITLE_ON } else { texts::FG_TITLE_OFF }).font(title(19.0)).color(TITLE));
        ui.add_space(6.0);
        ui.label(RichText::new(texts::FG_CONFIRM).font(text(14.5)).color(TEXT));
        ui.add_space(14.0);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let size = vec2(124.0, 40.0);
            let accept = widgets::button(ui, if turn_on { texts::TURN_ON } else { texts::TURN_OFF }, size, Kind::Accept, true).clicked();
            let cancel = widgets::button(ui, texts::CANCEL, size, Kind::Plain, true).clicked();
            if accept {
                st.frame_generation = turn_on;
                st.shaders = Shaders::Pending;
            }
            accept || cancel
        })
        .inner
    });
    if modal.inner || modal.should_close() {
        st.asking = false;
    }
}

fn main() -> eframe::Result {
    let mut args = std::env::args().skip(1);
    let shots = match (args.next().as_deref(), args.next()) {
        (Some("--shots"), Some(dir)) => Some(shots::Shots::new(dir.into())),
        _ => None,
    };
    let viewport = egui::ViewportBuilder::default().with_title(texts::APP).with_inner_size(CLIENT).with_min_inner_size([940.0, 620.0]);
    let options = eframe::NativeOptions { viewport, centered: true, ..Default::default() };
    eframe::run_native("regaliant-launcher-ui", options, Box::new(|cc| Ok(Box::new(App::new(cc, shots)))))
}
