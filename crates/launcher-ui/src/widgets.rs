//! The launcher's own controls. Each is an egui widget with a keyboard focus ring and a name
//! for screen readers.

use crate::theme::*;
use eframe::egui::{self, Align2, Color32, CornerRadius, CursorIcon, Margin, Painter, Pos2, Rect, Response, Sense, Shape, StrokeKind, Ui, Vec2, WidgetInfo, WidgetType, pos2, vec2};

#[derive(Clone, Copy, PartialEq)]
pub enum Icon {
    Play,
    Sliders,
    Gear,
    /// A page of text.
    Lines,
    Check,
    Info,
    Cross,
    Warning,
    Chevron { open: bool },
}

/// An icon drawn in a 20-unit square round `c`.
pub fn icon(p: &Painter, c: Pos2, what: Icon, colour: Color32) {
    let s = stroke(1.6, colour);
    let at = |x: f32, y: f32| c + vec2(x, y);
    let line = |v: &[(f32, f32)]| {
        p.add(Shape::line(v.iter().map(|&(x, y)| at(x, y)).collect(), s));
    };
    match what {
        Icon::Play => {
            p.add(Shape::closed_line(vec![at(-5.0, -7.0), at(7.0, 0.0), at(-5.0, 7.0)], s));
        }
        Icon::Sliders => {
            for (y, knob) in [(-5.5, 3.0), (0.0, -3.5), (5.5, 1.5)] {
                line(&[(-8.0, y), (knob - 2.4, y)]);
                line(&[(knob + 2.4, y), (8.0, y)]);
                p.circle_stroke(at(knob, y), 2.2, s);
            }
        }
        Icon::Gear => {
            p.circle_stroke(c, 5.0, s);
            p.circle_stroke(c, 1.8, s);
            for i in 0..8 {
                let d = Vec2::angled(i as f32 * std::f32::consts::FRAC_PI_4);
                p.line_segment([c + 5.0 * d, c + 8.2 * d], stroke(2.4, colour));
            }
        }
        Icon::Lines => {
            p.rect_stroke(Rect::from_center_size(c, vec2(13.0, 16.0)), CornerRadius::same(2), s, StrokeKind::Middle);
            for y in [-3.5, 0.0, 3.5] {
                line(&[(-3.5, y), (3.5, y)]);
            }
        }
        Icon::Check => line(&[(-6.0, 0.5), (-2.0, 4.5), (6.5, -4.5)]),
        Icon::Cross => {
            line(&[(-5.0, -5.0), (5.0, 5.0)]);
            line(&[(5.0, -5.0), (-5.0, 5.0)]);
        }
        Icon::Info => {
            p.circle_stroke(c, 7.5, s);
            line(&[(0.0, -0.8), (0.0, 3.8)]);
            p.circle_filled(at(0.0, -3.6), 1.1, colour);
        }
        Icon::Warning => {
            p.add(Shape::closed_line(vec![at(0.0, -7.0), at(8.0, 6.5), at(-8.0, 6.5)], s));
            line(&[(0.0, -2.4), (0.0, 2.2)]);
            p.circle_filled(at(0.0, 4.5), 1.0, colour);
        }
        Icon::Chevron { open: true } => line(&[(-5.0, -2.5), (0.0, 2.5), (5.0, -2.5)]),
        Icon::Chevron { open: false } => line(&[(-2.5, -5.0), (2.5, 0.0), (-2.5, 5.0)]),
    }
}

fn focus_ring(ui: &Ui, r: &Response, radius: u8) {
    if r.has_focus() {
        ui.painter().rect_stroke(r.rect.expand(3.0), CornerRadius::same(radius + 3), stroke(2.0, SOUL), StrokeKind::Middle);
    }
}

fn hand(r: Response) -> Response {
    r.on_hover_cursor(CursorIcon::PointingHand)
}

/// A card with its title.
pub fn card<R>(ui: &mut Ui, title_text: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .fill(CARD)
        .stroke(stroke(1.0, EDGE))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(24, 20))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if !title_text.is_empty() {
                ui.label(egui::RichText::new(title_text).font(title(17.0)).color(TITLE));
                ui.add_space(6.0);
            }
            add(ui)
        })
        .inner
}

/// A page's entry in the side bar.
pub fn nav(ui: &mut Ui, what: Icon, label: &str, selected: bool) -> Response {
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
    r.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, selected, label));
    let p = ui.painter();
    if selected || r.hovered() {
        p.rect_filled(rect, CornerRadius::same(8), if selected { CARD } else { CARD_HOVER.gamma_multiply(0.6) });
    }
    if selected {
        p.rect_stroke(rect, CornerRadius::same(8), stroke(1.0, EDGE), StrokeKind::Inside);
        p.rect_filled(Rect::from_min_size(rect.left_top() + vec2(0.0, 10.0), vec2(3.0, 20.0)), CornerRadius::same(2), SOUL);
    }
    let colour = if selected { TEXT } else { TEXT_2 };
    icon(p, pos2(rect.left() + 26.0, rect.center().y), what, if selected { SOUL } else { TEXT_2 });
    p.text(pos2(rect.left() + 50.0, rect.center().y), Align2::LEFT_CENTER, label, text(15.0), colour);
    focus_ring(ui, &r, 8);
    hand(r)
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    /// The one main button: Play.
    Main,
    /// An action's button in a dialog.
    Accept,
    Plain,
}

/// A button of `size`, wider where its name needs it.
pub fn button(ui: &mut Ui, label: &str, size: Vec2, kind: Kind, enabled: bool) -> Response {
    let font = if kind == Kind::Main { title(20.0) } else { text(14.5) };
    let name = ui.painter().layout_no_wrap(label.to_owned(), font.clone(), TEXT).size().x;
    let size = vec2(size.x.max(name + 32.0), size.y);
    let (rect, r) = ui.allocate_exact_size(size, if enabled { Sense::click() } else { Sense::hover() });
    r.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, label));
    let over = enabled && (r.hovered() || r.has_focus());
    let (fill, edge, ink) = match kind {
        Kind::Main if enabled => (if over { EMBER_HOVER } else { EMBER }, Color32::TRANSPARENT, BG),
        Kind::Main => (CARD, EDGE, CONTROL_EDGE),
        Kind::Accept => (ACTIVE, if over { SOUL } else { Color32::TRANSPARENT }, TEXT),
        Kind::Plain if !enabled => (CARD, EDGE, CONTROL_EDGE),
        Kind::Plain => (if over { CARD_HOVER } else { CARD }, CONTROL_EDGE, TEXT),
    };
    let p = ui.painter();
    p.rect(rect, CornerRadius::same(8), fill, stroke(1.0, edge), StrokeKind::Inside);
    p.text(rect.center(), Align2::CENTER_CENTER, label, font, ink);
    focus_ring(ui, &r, 8);
    if enabled { hand(r) } else { r }
}

/// An on/off switch with its name; clicking the name works too.
pub fn switch(ui: &mut Ui, on: bool, label: &str) -> Response {
    let galley = ui.painter().layout_no_wrap(label.to_owned(), text(16.0), TEXT);
    let (rect, r) = ui.allocate_exact_size(vec2(44.0 + 14.0 + galley.size().x, 26.0), Sense::click());
    r.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, on, label));
    let t = ui.ctx().animate_bool(r.id, on);
    let track = Rect::from_min_size(pos2(rect.left(), rect.center().y - 12.0), vec2(44.0, 24.0));
    let p = ui.painter();
    p.rect(track, CornerRadius::same(12), if on { ACTIVE } else { BG }, stroke(1.0, if on || r.hovered() { SOUL } else { CONTROL_EDGE }), StrokeKind::Inside);
    p.circle_filled(pos2(egui::lerp(track.left() + 12.0..=track.right() - 12.0, t), track.center().y), 8.0, if on { TEXT } else { TEXT_2 });
    p.galley(pos2(track.right() + 14.0, rect.center().y - galley.size().y / 2.0), galley, TEXT);
    focus_ring(ui, &r, 8);
    hand(r)
}

/// A list that opens under its button, one of its items chosen; the one clicked. `name`: what it
/// chooses, for screen readers.
pub fn dropdown(ui: &mut Ui, name: &str, items: &[&str], chosen: usize) -> Option<usize> {
    let (rect, r) = ui.allocate_exact_size(vec2(220.0, 38.0), Sense::click());
    let shown = items.get(chosen).copied().unwrap_or_default();
    r.widget_info(|| WidgetInfo::labeled(WidgetType::ComboBox, ui.is_enabled(), format!("{name}: {shown}")));
    let popup = egui::Popup::menu(&r).width(rect.width()).gap(4.0).frame(egui::Frame::new().fill(CARD).stroke(stroke(1.0, CONTROL_EDGE)).corner_radius(CornerRadius::same(8)).inner_margin(Margin::same(4)));
    let open = popup.is_open();
    let p = ui.painter();
    p.rect(rect, CornerRadius::same(8), if r.hovered() || open { CARD_HOVER } else { BG }, stroke(1.0, if open { SOUL } else { CONTROL_EDGE }), StrokeKind::Inside);
    p.text(pos2(rect.left() + 14.0, rect.center().y), Align2::LEFT_CENTER, shown, text(15.0), TEXT);
    icon(p, pos2(rect.right() - 18.0, rect.center().y), Icon::Chevron { open: true }, TEXT_2);
    focus_ring(ui, &r, 8);
    hand(r);
    let mut clicked = None;
    popup.show(|ui| {
        // (A long one, such as a screen's resolutions, scrolls.)
        egui::ScrollArea::vertical().max_height(8.0 * 36.0).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for (i, item) in items.iter().enumerate() {
                let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
                let on = i == chosen;
                r.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, on, *item));
                let p = ui.painter();
                if on || r.hovered() || r.has_focus() {
                    p.rect_filled(rect, CornerRadius::same(6), if on { ACTIVE.gamma_multiply(0.6) } else { CARD_HOVER });
                }
                p.text(pos2(rect.left() + 10.0, rect.center().y), Align2::LEFT_CENTER, item, text(15.0), if on { TEXT } else { TEXT_2 });
                if hand(r).clicked() {
                    clicked = Some(i);
                }
            }
        });
    });
    clicked
}

/// The heading that opens and closes a section.
pub fn fold(ui: &mut Ui, label: &str, open: bool) -> Response {
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
    r.widget_info(|| WidgetInfo::selected(WidgetType::CollapsingHeader, true, open, label));
    let p = ui.painter();
    p.text(rect.left_center(), Align2::LEFT_CENTER, label, title(17.0), if r.hovered() { TEXT } else { TITLE });
    icon(p, pos2(rect.right() - 10.0, rect.center().y), Icon::Chevron { open }, TEXT_2);
    focus_ring(ui, &r, 4);
    hand(r)
}

/// One of a set of choices: its name, what it is for, and a badge on the recommended one.
pub fn choice(ui: &mut Ui, width: f32, label: &str, hint: &str, badge: Option<&str>, selected: bool) -> Response {
    let (rect, r) = ui.allocate_exact_size(vec2(width, 76.0), Sense::click());
    r.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, true, selected, format!("{label}. {hint} {}", badge.unwrap_or(""))));
    let p = ui.painter();
    let fill = if selected { ACTIVE.gamma_multiply(0.45) } else if r.hovered() { CARD_HOVER } else { BG };
    p.rect(rect, CornerRadius::same(8), fill, stroke(1.0, if selected { SOUL } else { CONTROL_EDGE }), StrokeKind::Inside);
    let dot = rect.left_top() + vec2(24.0, 27.0);
    p.circle_stroke(dot, 7.5, stroke(1.5, if selected { SOUL } else { CONTROL_EDGE }));
    if selected {
        p.circle_filled(dot, 4.0, SOUL);
    }
    let name = p.text(pos2(rect.left() + 44.0, dot.y), Align2::LEFT_CENTER, label, text(15.5), TEXT);
    p.text(pos2(rect.left() + 44.0, rect.top() + 52.0), Align2::LEFT_CENTER, hint, text(13.5), TEXT_2);
    if let Some(b) = badge {
        pill(p, pos2(name.right() + 12.0, dot.y), b, TITLE, EDGE);
    }
    focus_ring(ui, &r, 8);
    hand(r)
}

/// A row of short choices, one of them chosen; the one clicked.
pub fn segments(ui: &mut Ui, labels: &[&str], chosen: usize) -> Option<usize> {
    let gap = 10.0;
    let width = (ui.available_width() - gap * (labels.len() as f32 - 1.0)) / labels.len() as f32;
    let mut clicked = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for (i, label) in labels.iter().enumerate() {
            let (rect, r) = ui.allocate_exact_size(vec2(width, 42.0), Sense::click());
            let on = i == chosen;
            r.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, true, on, *label));
            let p = ui.painter();
            let fill = if on { ACTIVE.gamma_multiply(0.45) } else if r.hovered() { CARD_HOVER } else { BG };
            p.rect(rect, CornerRadius::same(8), fill, stroke(1.0, if on { SOUL } else { CONTROL_EDGE }), StrokeKind::Inside);
            p.text(rect.center(), Align2::CENTER_CENTER, label, text(15.0), if on { TEXT } else { TEXT_2 });
            focus_ring(ui, &r, 8);
            if hand(r).clicked() {
                clicked = Some(i);
            }
        }
    });
    clicked
}

/// A small rounded label with its left middle at `at`; returns where it ends.
pub fn pill(p: &Painter, at: Pos2, label: &str, ink: Color32, edge: Color32) -> f32 {
    let g = p.layout_no_wrap(label.to_owned(), text(12.5), ink);
    let rect = Rect::from_min_size(at - vec2(0.0, 12.0), vec2(g.size().x + 22.0, 24.0));
    p.rect(rect, CornerRadius::same(12), BG.gamma_multiply(0.85), stroke(1.0, edge), StrokeKind::Inside);
    p.galley(rect.center() - g.size() / 2.0, g, ink);
    rect.right()
}

/// A line of the checks: an icon, what it is about and how it stands.
pub fn check_line(ui: &mut Ui, what: Icon, colour: Color32, label: &str, state: &str) {
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
    r.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, format!("{label}: {state}")));
    let p = ui.painter();
    icon(p, pos2(rect.left() + 10.0, rect.center().y), what, colour);
    p.text(pos2(rect.left() + 34.0, rect.center().y), Align2::LEFT_CENTER, label, text(14.5), TEXT_2);
    // (A long one, such as what a folder lacks, is cut at the card's edge and whole in its hint.)
    let mut job = egui::text::LayoutJob::simple_singleline(state.to_owned(), text(14.5), if colour == ERROR { ERROR } else { TEXT });
    job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width() - 170.0);
    let g = p.layout_job(job);
    let cut = g.elided;
    p.galley(pos2(rect.left() + 170.0, rect.center().y - g.size().y / 2.0), g, TEXT);
    if cut {
        r.on_hover_text(state);
    }
}

pub fn progress(ui: &mut Ui, width: f32, part: f32) {
    let (rect, r) = ui.allocate_exact_size(vec2(width, 6.0), Sense::hover());
    r.widget_info(|| WidgetInfo::labeled(WidgetType::ProgressIndicator, true, format!("{:.0} %", part * 100.0)));
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(3), EDGE);
    p.rect_filled(Rect::from_min_size(rect.min, vec2(rect.width() * part.clamp(0.0, 1.0), 6.0)), CornerRadius::same(3), SOUL);
}
