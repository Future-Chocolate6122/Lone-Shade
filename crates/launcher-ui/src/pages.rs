//! The window's drawing: the side bar, the pages, the bottom bar and the dialogs, from a
//! `View`; what the player does comes back as `Action`s.

use crate::options::{self, Card};
use crate::texts;
use crate::theme::*;
use crate::view::{Action, Dialog, Game, Gpu, Shaders, View};
use crate::widgets::{self, Icon, Kind};
use launcher_core::settings::{AntiAliasing, FrameGeneration};
use eframe::egui::{self, Align, Align2, Layout, Margin, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};

#[derive(Clone, Copy, PartialEq)]
pub enum Page {
    Play,
    Settings,
    Graphics,
}

/// What the window itself remembers.
#[derive(Clone)]
pub struct Place {
    pub page: Page,
    pub advanced: bool,
}

/// The logo's side in the side bar.
pub const LOGO: f32 = 48.0;

/// The window's pictures.
pub struct Art {
    pub banner: egui::TextureHandle,
    pub logo: egui::TextureHandle,
}

pub fn draw(ctx: &egui::Context, v: &View, at: &mut Place, art: &Art) -> Vec<Action> {
    let mut acts = Vec::new();
    side_bar(ctx, at, &art.logo, &mut acts);
    bottom_bar(ctx, v, &mut acts);
    egui::CentralPanel::default().frame(egui::Frame::new().fill(BG)).show(ctx, |ui| {
        header(ui, v, at.page, &art.banner);
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            egui::Frame::new().inner_margin(Margin { left: 28, right: 28, top: 8, bottom: 20 }).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                match at.page {
                    Page::Play => play_page(ui, v, &mut acts),
                    Page::Settings => settings_page(ui, v, &mut acts),
                    Page::Graphics => graphics_page(ui, v, at, &mut acts),
                }
            });
        });
    });
    if let Some(d) = &v.dialog {
        dialog(ctx, d, &mut acts);
    }
    acts
}

fn side_bar(ctx: &egui::Context, at: &mut Place, logo: &egui::TextureHandle, acts: &mut Vec<Action>) {
    let frame = egui::Frame::new().fill(SIDE).inner_margin(Margin::symmetric(14, 20));
    let panel = egui::SidePanel::left("side").exact_width(236.0).resizable(false).show_separator_line(false).frame(frame).show(ctx, |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.image((logo.id(), vec2(LOGO, LOGO)));
            ui.vertical(|ui| {
                ui.add_space(2.0);
                ui.label(RichText::new(texts::APP).font(title(20.0)).color(TEXT));
                ui.label(RichText::new(format!("v{} · {}", env!("CARGO_PKG_VERSION"), texts::BASED_ON)).font(text(11.5)).color(TEXT_2));
            });
        });
        ui.add_space(22.0);
        for (page, icon, label) in [(Page::Play, Icon::Play, texts::NAV_PLAY), (Page::Settings, Icon::Gear, texts::NAV_SETTINGS), (Page::Graphics, Icon::Sliders, texts::NAV_GRAPHICS)] {
            if widgets::nav(ui, icon, label, at.page == page).clicked() {
                at.page = page;
            }
        }
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            if widgets::nav(ui, Icon::Lines, texts::OPEN_LOGS, false).clicked() {
                acts.push(Action::OpenLogs);
            }
        });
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

fn header(ui: &mut Ui, v: &View, page: Page, banner: &egui::TextureHandle) {
    // The page's name over a lower picture; Play has the game's.
    let name = match page {
        Page::Play => None,
        Page::Settings => Some(texts::NAV_SETTINGS),
        Page::Graphics => Some(texts::NAV_GRAPHICS),
    };
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), if name.is_some() { 150.0 } else { 250.0 }), Sense::hover());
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
    let x = rect.left() + 0.68 * rect.width();
    fade(&p, Rect::from_min_max(rect.min, pos2(x, rect.bottom())), [BG.gamma_multiply(0.94), clear, BG.gamma_multiply(0.94), clear]);
    fade(&p, Rect::from_min_max(pos2(rect.left(), rect.bottom() - 0.45 * rect.height()), rect.max), [clear, clear, BG, BG]);
    let left = rect.left() + 40.0;
    if let Some(name) = name {
        p.text(pos2(left, rect.center().y), Align2::LEFT_CENTER, name, title(36.0), TEXT);
        return;
    }
    p.text(pos2(left, rect.center().y - 22.0), Align2::LEFT_CENTER, texts::GAME, title(50.0), TEXT);
    let (label, edge) = match (&v.game, &v.shaders) {
        _ if v.running => (texts::RUNNING, SOUL),
        (Game::None, _) => (texts::CHOOSE_FOLDER, ERROR),
        (Game::Bad(_), _) => (texts::BAD_FOLDER, ERROR),
        (_, Shaders::Preparing { .. }) => (texts::PREPARING, SOUL),
        (Game::Checking, _) | (_, Shaders::Checking) => (texts::CHECKING, CONTROL_EDGE),
        _ => (texts::READY, SOUL),
    };
    widgets::pill(&p, pos2(left, rect.center().y + 34.0), label, TEXT, edge);
}

fn play_page(ui: &mut Ui, v: &View, acts: &mut Vec<Action>) {
    widgets::card(ui, texts::FOLDER, |ui| {
        ui.allocate_ui_with_layout(vec2(ui.available_width(), 38.0), Layout::right_to_left(Align::Center), |ui| {
            let label = if v.folder.is_some() { texts::CHANGE } else { texts::CHOOSE };
            if widgets::button(ui, label, vec2(120.0, 38.0), Kind::Plain, v.idle()).clicked() {
                acts.push(Action::ChooseFolder);
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let (shown, colour) = match &v.folder {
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
        let mut line = |icon, colour, label, state: &str| widgets::check_line(ui, icon, colour, label, state);
        match &v.game {
            Game::None => line(Icon::Cross, ERROR, texts::CHECK_GAME, texts::GAME_MISSING),
            Game::Checking => line(Icon::Info, TEXT_2, texts::CHECK_GAME, texts::CHECKING),
            Game::Ready { version, tested: true } => line(Icon::Check, SOUL, texts::CHECK_GAME, &texts::version(version, true)),
            Game::Ready { version, tested: false } => line(Icon::Warning, EMBER, texts::CHECK_GAME, &texts::version(version, false)),
            Game::Bad(why) => line(Icon::Cross, ERROR, texts::CHECK_GAME, why),
        }
        match &v.gpu {
            Gpu::Reading => line(Icon::Info, TEXT_2, texts::CHECK_GPU, texts::CHECKING),
            Gpu::Ready(g) => line(Icon::Check, SOUL, texts::CHECK_GPU, g),
            Gpu::Bad => line(Icon::Cross, ERROR, texts::CHECK_GPU, texts::GPU_BAD),
        }
        match &v.shaders {
            Shaders::Unknown => line(Icon::Info, TEXT_2, texts::CHECK_SHADERS, texts::SHADERS_UNKNOWN),
            Shaders::Checking => line(Icon::Info, TEXT_2, texts::CHECK_SHADERS, texts::CHECKING),
            Shaders::Ready => line(Icon::Check, SOUL, texts::CHECK_SHADERS, texts::SHADERS_OK),
            Shaders::Pending(why) => line(Icon::Info, TEXT_2, texts::CHECK_SHADERS, why),
            Shaders::GivenUp => line(Icon::Warning, EMBER, texts::CHECK_SHADERS, texts::SHADERS_GIVEN_UP),
            Shaders::Preparing { part, .. } => line(Icon::Info, TEXT_2, texts::CHECK_SHADERS, &format!("{}, {:.0} %", texts::PREPARING, part * 100.0)),
        }
        if v.shaders == Shaders::GivenUp {
            ui.horizontal(|ui| {
                ui.add_space(170.0);
                if widgets::button(ui, texts::PREPARE_AGAIN, vec2(110.0, 32.0), Kind::Plain, v.can_play()).clicked() {
                    acts.push(Action::PrepareAgain);
                }
            });
        }
    });
}

/// A setting's row: its name and what it is for, and its list at the right; the one clicked.
fn row(ui: &mut Ui, label: &str, hint: &str, names: &[&str], chosen: usize) -> Option<usize> {
    let mut picked = None;
    ui.allocate_ui_with_layout(vec2(ui.available_width(), 44.0), Layout::right_to_left(Align::Center), |ui| {
        picked = widgets::dropdown(ui, label, names, chosen).filter(|&i| i != chosen);
        ui.add_space(12.0);
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.add_space(if hint.is_empty() { 12.0 } else { 3.0 });
                ui.label(RichText::new(label).font(text(15.0)).color(TEXT));
                if !hint.is_empty() {
                    ui.add(egui::Label::new(RichText::new(hint).font(text(13.0)).color(TEXT_2)).truncate());
                }
            });
        });
    });
    picked
}

/// The rows of a card's settings (`options::SETTINGS`), those `shown` allows.
fn rows(ui: &mut Ui, v: &View, card: Card, shown: impl Fn(&str) -> bool, acts: &mut Vec<Action>) {
    for (i, s) in options::SETTINGS.iter().enumerate().filter(|(_, s)| s.card == card && shown(s.id)) {
        let chosen = v.settings[i].saturating_sub(s.first) as usize;
        if let Some(n) = row(ui, s.label, s.hint, s.values, chosen) {
            acts.push(Action::Set(i, s.first + n as u32));
        }
    }
}

/// A row of this PC's devices.
fn devices(ui: &mut Ui, label: &str, hint: &str, list: &crate::view::List) -> Option<usize> {
    let names: Vec<&str> = list.names.iter().map(String::as_str).collect();
    row(ui, label, hint, &names, list.chosen)
}

/// Why a page's settings cannot change now.
fn locked(ui: &mut Ui, v: &View) {
    if !v.idle() {
        ui.label(RichText::new(texts::LOCKED).font(text(14.0)).color(TEXT_2));
        ui.add_space(4.0);
    }
}

/// The programs to close, each with a switch and what it holds.
fn programs(ui: &mut Ui, v: &View, acts: &mut Vec<Action>) {
    let all = match &v.programs {
        None => return drop(ui.label(RichText::new(texts::PROGRAMS_READING).font(text(14.0)).color(TEXT_2))),
        Some(p) if p.is_empty() => return drop(ui.label(RichText::new(texts::PROGRAMS_NONE).font(text(14.0)).color(TEXT_2))),
        Some(p) => p,
    };
    for (i, p) in all.iter().enumerate() {
        ui.allocate_ui_with_layout(vec2(ui.available_width(), 32.0), Layout::right_to_left(Align::Center), |ui| {
            let held = p.mib.map_or(texts::PROGRAM_NOT_OPEN.to_string(), |m| format!("{m} MB"));
            ui.label(RichText::new(held).font(text(14.0)).color(TEXT_2));
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.push_id(i, |ui| {
                    if widgets::switch(ui, p.chosen, &p.name).clicked() {
                        acts.push(Action::CloseProgram(i));
                    }
                });
            });
        });
    }
}

fn settings_page(ui: &mut Ui, v: &View, acts: &mut Vec<Action>) {
    locked(ui, v);
    widgets::card(ui, texts::START, |ui| {
        ui.add_enabled_ui(v.idle(), |ui| {
            if widgets::switch(ui, v.skip_intro, texts::SKIP_INTRO).clicked() {
                acts.push(Action::SkipIntro(!v.skip_intro));
            }
        });
        ui.add_space(2.0);
        ui.label(RichText::new(texts::SKIP_INTRO_HINT).font(text(14.0)).color(TEXT_2));
    });
    ui.add_space(8.0);
    widgets::card(ui, texts::PROGRAMS, |ui| {
        ui.add_enabled_ui(v.idle(), |ui| {
            if widgets::switch(ui, v.close_programs, texts::CLOSE_PROGRAMS).clicked() {
                acts.push(Action::ClosePrograms(!v.close_programs));
            }
        });
        ui.add_space(2.0);
        ui.label(RichText::new(texts::CLOSE_PROGRAMS_HINT).font(text(14.0)).color(TEXT_2));
        if v.close_programs {
            ui.add_space(6.0);
            ui.add_enabled_ui(v.idle(), |ui| programs(ui, v, acts));
        }
    });
    ui.add_space(8.0);
    widgets::card(ui, texts::INTERFACE, |ui| {
        ui.add_enabled_ui(v.idle(), |ui| rows(ui, v, Card::Interface, |_| true, acts));
    });
    ui.add_space(8.0);
    widgets::card(ui, texts::SOUND, |ui| {
        ui.add_enabled_ui(v.idle(), |ui| {
            if let Some(i) = devices(ui, texts::SOUND_DEVICE, "", &v.sound) {
                acts.push(Action::Sound(i));
            }
            rows(ui, v, Card::Sound, |_| true, acts);
        });
    });
    ui.add_space(8.0);
    widgets::card(ui, texts::GAME_AND_SAVES, |ui| {
        ui.add_enabled_ui(v.idle(), |ui| rows(ui, v, Card::Game, |_| true, acts));
    });
}

fn graphics_page(ui: &mut Ui, v: &View, at: &mut Place, acts: &mut Vec<Action>) {
    locked(ui, v);
    widgets::card(ui, texts::AA, |ui| {
        let names: Vec<&str> = v.anti_aliasing_offered.iter().map(|&a| texts::anti_aliasing(a).0).collect();
        let chosen = v.anti_aliasing_offered.iter().position(|&a| a == v.anti_aliasing).unwrap_or(0);
        ui.add_enabled_ui(v.idle(), |ui| {
            if let Some(i) = widgets::segments(ui, &names, chosen).filter(|&i| i != chosen) {
                acts.push(Action::AntiAliasing(v.anti_aliasing_offered[i]));
            }
        });
        ui.add_space(2.0);
        ui.label(RichText::new(texts::anti_aliasing(v.anti_aliasing).1).font(text(14.0)).color(TEXT_2));
        if v.dlss_missing {
            ui.label(RichText::new(texts::NVIDIA_MISSING).font(text(14.0)).color(TEXT));
        }
        ui.add_space(6.0);
        // (An upscaler sets the size the game draws at by its mode.)
        let upscaler = !matches!(v.anti_aliasing, AntiAliasing::Taa | AntiAliasing::Off);
        let shown = |id: &str| match id {
            "UpscaleMode" => upscaler,
            "DlssModel" => v.anti_aliasing == AntiAliasing::Dlss,
            _ => !upscaler,
        };
        ui.add_enabled_ui(v.idle(), |ui| rows(ui, v, Card::Upscaler, shown, acts));
    });
    ui.add_space(8.0);
    widgets::card(ui, "", |ui| {
        ui.add_enabled_ui(v.idle(), |ui| {
            ui.allocate_ui_with_layout(vec2(ui.available_width(), 38.0), Layout::right_to_left(Align::Center), |ui| {
                let names: Vec<&str> = v.frame_generation_offered.iter().map(|&f| texts::frame_generation(f)).collect();
                let chosen = v.frame_generation_offered.iter().position(|&f| f == v.frame_generation).unwrap_or(0);
                if let Some(i) = widgets::dropdown(ui, texts::FG, &names, chosen).filter(|&i| i != chosen) {
                    acts.push(Action::FrameGeneration(v.frame_generation_offered[i]));
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.label(RichText::new(texts::FG).font(title(17.0)).color(TITLE));
                });
            });
        });
        ui.add_space(2.0);
        ui.label(RichText::new(texts::FG_HINT).font(text(14.0)).color(TEXT_2));
        if v.frame_generation_missing {
            ui.label(RichText::new(texts::NVIDIA_MISSING).font(text(14.0)).color(TEXT));
        }
        if v.more_frames && v.frame_generation == FrameGeneration::Nvidia {
            ui.add_enabled_ui(v.idle(), |ui| rows(ui, v, Card::FrameGeneration, |_| true, acts));
        }
    });
    ui.add_space(8.0);
    widgets::card(ui, texts::SCREEN, |ui| {
        ui.add_enabled_ui(v.idle(), |ui| {
            for (label, hint, list, act) in [
                (texts::MONITOR, "", &v.monitor, Action::Monitor as fn(usize) -> Action),
                (texts::RESOLUTION, texts::RESOLUTION_HINT, &v.resolution, Action::Resolution),
                (texts::REFRESH, texts::REFRESH_HINT, &v.refresh, Action::Refresh),
            ] {
                if let Some(i) = devices(ui, label, hint, list) {
                    acts.push(act(i));
                }
            }
            rows(ui, v, Card::Screen, |_| true, acts);
        });
    });
    ui.add_space(8.0);
    widgets::card(ui, "", |ui| {
        if widgets::fold(ui, texts::ADVANCED, at.advanced).clicked() {
            at.advanced = !at.advanced;
        }
        if at.advanced {
            ui.add_space(8.0);
            ui.add_enabled_ui(v.idle(), |ui| {
                textures(ui, v, acts);
                ui.add_space(8.0);
                // (Custom: shown where the settings match no preset, not to be chosen.)
                let at = options::preset(&v.settings);
                let mut names: Vec<&str> = options::PRESETS.iter().map(|p| p.0).collect();
                if at.is_none() {
                    names.push(options::PRESET_CUSTOM);
                }
                if let Some(i) = row(ui, options::PRESET, options::PRESET_HINT, &names, at.unwrap_or(names.len() - 1)).filter(|&i| i < options::PRESETS.len()) {
                    acts.push(Action::Preset(i));
                }
                rows(ui, v, Card::Quality, |_| true, acts);
            });
        }
    });
}

fn textures(ui: &mut Ui, v: &View, acts: &mut Vec<Action>) {
    ui.label(RichText::new(texts::TEXTURES).font(text(15.5)).color(TEXT));
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        let gap = 16.0;
        ui.spacing_mut().item_spacing.x = gap;
        let width = (ui.available_width() - gap) / 2.0;
        for (full, name, hint) in [(false, texts::REDUCED, texts::REDUCED_HINT), (true, texts::FULL, texts::FULL_HINT)] {
            let badge = (full == v.full_recommended).then_some(texts::RECOMMENDED);
            if widgets::choice(ui, width, name, hint, badge, v.full_textures == full).clicked() && v.full_textures != full {
                acts.push(Action::FullTextures(full));
            }
        }
    });
    if v.full_textures && !v.full_recommended {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
            widgets::icon(ui.painter(), r.center(), Icon::Warning, EMBER);
            ui.add(egui::Label::new(RichText::new(texts::FULL_WARNING).font(text(14.0)).color(TEXT)).wrap());
        });
    }
}

fn bottom_bar(ctx: &egui::Context, v: &View, acts: &mut Vec<Action>) {
    let frame = egui::Frame::new().fill(SIDE).stroke(Stroke::NONE).inner_margin(Margin::symmetric(28, 14));
    let panel = egui::TopBottomPanel::bottom("bottom").exact_height(82.0).show_separator_line(false).frame(frame).show(ctx, |ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let size = vec2(210.0, 54.0);
            // What goes on, with its bar: the shaders, or NVIDIA's files.
            let going = match (&v.shaders, v.download) {
                (&Shaders::Preparing { part, minutes, stopping }, _) => {
                    if widgets::button(ui, texts::STOP, size, Kind::Plain, !stopping).clicked() {
                        acts.push(Action::StopPreparing);
                    }
                    Some((part, if stopping { texts::STATUS_STOPPING.to_string() } else { texts::preparing(part, minutes) }))
                }
                (_, d) => {
                    if widgets::button(ui, texts::PLAY, size, Kind::Main, v.can_play()).clicked() {
                        acts.push(Action::Play);
                    }
                    d.map(|part| (part, format!("{}: {:.0} %", texts::STATUS_DOWNLOAD, part * 100.0)))
                }
            };
            if let Some((part, label)) = going {
                ui.add_space(16.0);
                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    ui.add_space(8.0);
                    ui.label(RichText::new(label).font(text(14.0)).color(TEXT));
                    ui.add_space(2.0);
                    widgets::progress(ui, ui.available_width(), part);
                });
                return;
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let usual = match (&v.game, &v.shaders) {
                    _ if v.running => texts::RUNNING,
                    (Game::None | Game::Bad(_), _) => texts::STATUS_NO_GAME,
                    (Game::Checking, _) | (_, Shaders::Checking) => texts::CHECKING,
                    (_, Shaders::Pending(_)) => texts::STATUS_PREPARE,
                    _ => texts::STATUS_READY,
                };
                let shown = v.note.as_deref().unwrap_or(usual);
                ui.add(egui::Label::new(RichText::new(shown).font(text(14.0)).color(TEXT_2)).truncate());
                if v.note.as_deref() == Some(texts::NOTE_LAST_CRASHED) && widgets::button(ui, texts::OPEN_LOGS, vec2(130.0, 34.0), Kind::Plain, true).clicked() {
                    acts.push(Action::OpenLogs);
                }
            });
        });
    });
    let r = panel.response.rect;
    edge_line(ctx, [r.left_top(), r.right_top()]);
}

fn dialog(ctx: &egui::Context, d: &Dialog, acts: &mut Vec<Action>) {
    let frame = egui::Frame::new().fill(CARD).stroke(stroke(1.0, EDGE)).corner_radius(10).inner_margin(Margin::same(26));
    let modal = egui::Modal::new(egui::Id::new(("dialog", &d.title))).backdrop_color(egui::Color32::from_black_alpha(170)).frame(frame).show(ctx, |ui| {
        ui.set_width(460.0);
        ui.label(RichText::new(&d.title).font(title(19.0)).color(TITLE));
        ui.add_space(6.0);
        ui.add(egui::Label::new(RichText::new(&d.text).font(text(14.5)).color(TEXT)).wrap());
        if !d.links.is_empty() {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                for (name, url) in &d.links {
                    if ui.link(RichText::new(name).font(text(14.0)).color(SOUL)).clicked() {
                        acts.push(Action::OpenLink(url));
                    }
                }
            });
        }
        ui.add_space(14.0);
        let size = vec2(132.0, 40.0);
        ui.allocate_ui_with_layout(vec2(ui.available_width(), size.y), Layout::right_to_left(Align::Center), |ui| {
            if widgets::button(ui, d.accept, size, Kind::Accept, true).clicked() {
                acts.push(Action::Answer(true));
            }
            if d.cancel.is_some_and(|c| widgets::button(ui, c, size, Kind::Plain, true).clicked()) {
                acts.push(Action::Answer(false));
            }
        });
    });
    // (Escape or a click outside it: no answer.)
    if modal.should_close() && !acts.iter().any(|a| matches!(a, Action::Answer(_))) {
        acts.push(Action::Dismiss);
    }
}
