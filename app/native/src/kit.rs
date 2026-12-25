// kit.rs - Controls drawn in MooDeX's own style: buttons, switches, chips, inputs, menus and picture cards.

use crate::gfx::*;
use crate::pics::Shot;
use crate::theme::{black, fade, glow, mix, white, T};
use egui::{
    pos2, vec2, Align2, Color32, CursorIcon, Id, Painter, Pos2, Rect, Response, Role, Sense, TextEdit, Ui, Vec2,
    WidgetInfo,
};

// A clickable area with a name for screen readers; Enter and Space press it when focused.
pub fn hit(ui: &Ui, r: Rect, id: impl std::hash::Hash + std::fmt::Debug, label: &str) -> Response {
    let x = ui.interact(r, ui.scope_id().with(id), Sense::click());
    x.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), label));
    if x.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    x
}

// 0 to 1 as the pointer rests on something or the keyboard selects it.
pub fn warm(ui: &Ui, x: &Response) -> f32 {
    switch(ui.ctx(), x.id.with("warm"), x.hovered() || x.has_focus(), 0.16)
}

pub fn ring(p: &Painter, x: &Response, r: Rect, round: f32, t: &T) {
    if x.has_focus() {
        stroke(p, r.expand(3.0), round + 3.0, 2.0, t.accent_hi);
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Primary,
    Plain,
    Ghost,
    Danger,
    Glass,
    Gold,
}

pub struct Btn<'a> {
    text: &'a str,
    icon: &'a str,
    kind: Kind,
    h: f32,
    on: bool,
}

pub fn btn(text: &str) -> Btn<'_> {
    Btn { text, icon: "", kind: Kind::Plain, h: 38.0, on: true }
}

impl<'a> Btn<'a> {
    pub fn icon(mut self, i: &'a str) -> Self {
        self.icon = i;
        self
    }
    pub fn kind(mut self, k: Kind) -> Self {
        self.kind = k;
        self
    }
    pub fn h(mut self, h: f32) -> Self {
        self.h = h;
        self
    }
    pub fn small(self) -> Self {
        self.h(32.0)
    }
    pub fn enabled(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    fn style(&self, c: Color32) -> St {
        let big = self.h >= 48.0;
        St(
            if big {
                17.0
            } else if self.h < 36.0 {
                13.0
            } else {
                14.0
            },
            if big { BOLD } else { SEMI },
            c,
        )
    }

    pub fn width(&self, p: &Painter) -> f32 {
        let i = if self.icon.is_empty() { 0.0 } else { self.h * 0.46 + if self.text.is_empty() { 0.0 } else { 8.0 } };
        let w = if self.text.is_empty() { 0.0 } else { width_of(p, self.text, self.style(Color32::WHITE)) };
        if self.text.is_empty() {
            self.h
        } else {
            (w + i + self.h * 0.86).ceil()
        }
    }

    // In the flow of a layout.
    pub fn show(self, ui: &mut Ui, t: &T) -> Response {
        let (_, r) = ui.allocate_space(vec2(self.width(ui.painter()), self.h));
        let id = ui.next_auto_id();
        ui.skip_ahead_auto_ids(1);
        self.draw(ui, t, r, id)
    }

    // At a fixed place; returns where it was drawn through the response's rect.
    pub fn at(self, ui: &Ui, t: &T, min: Pos2, id: impl std::hash::Hash + std::fmt::Debug) -> Response {
        let r = Rect::from_min_size(min, vec2(self.width(ui.painter()), self.h));
        let id = ui.scope_id().with(id);
        self.draw(ui, t, r, id)
    }

    fn draw(self, ui: &Ui, t: &T, r: Rect, id: Id) -> Response {
        let on = self.on && ui.is_enabled();
        let x = ui.interact(r, id, if on { Sense::click() } else { Sense::hover() });
        let name = if self.text.is_empty() { self.icon } else { self.text };
        x.widget_info(|| WidgetInfo::labeled(Role::Button, on, name));
        if on && x.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let h = if on { warm(ui, &x) } else { 0.0 };
        let down = switch(ui.ctx(), id.with("down"), on && x.is_pointer_button_down_on(), 0.08);
        let r2 = r.shrink2(vec2(r.width() * 0.012 + 0.6, 1.2) * down);
        let p = ui.painter();
        let round = if t.marquee { (self.h * 0.15).clamp(6.0, 8.0) } else { (self.h * 0.26).clamp(8.0, 12.0) };
        let (bg, ink) = match self.kind {
            Kind::Primary => (mix(t.accent, Color32::WHITE, 0.1 * h), Color32::WHITE),
            Kind::Plain => (mix(t.surface2, t.surface3, h), t.ink),
            Kind::Ghost => (fade(t.surface3, h), mix(t.ink2, t.ink, h)),
            Kind::Danger => (fade(t.bad, 0.1 + 0.12 * h), t.bad),
            Kind::Glass => (white(0.14 + 0.08 * h), Color32::WHITE),
            Kind::Gold => (mix(crate::theme::GOLD, crate::theme::GOLD_HI, h), Color32::from_rgb(40, 26, 4)),
        };
        let k = if on { 1.0 } else { 0.45 };
        if matches!(self.kind, Kind::Primary | Kind::Gold) && on && h > 0.01 {
            shadow(p, r2, 6.0, 18.0, fade(bg, 0.45 * h));
        }
        fill(p, r2, round, fade(bg, k));
        if self.kind == Kind::Plain {
            stroke(p, r2, round, 1.0, fade(t.line2, k));
        }
        ring(p, &x, r, round, t);
        let ink = fade(ink, k);
        if self.text.is_empty() {
            icon(p, self.icon, r2.center(), self.h * 0.46, ink);
            return x;
        }
        let st = self.style(ink);
        let mut left = r2.center().x - width_of(p, self.text, st) / 2.0;
        if !self.icon.is_empty() {
            let s = self.h * 0.46;
            left += (s + 8.0) / 2.0;
            icon(p, self.icon, pos2(left - 8.0 - s / 2.0, r2.center().y), s, ink);
        }
        text(p, pos2(left, r2.center().y), Align2::LEFT_CENTER, self.text, st);
        x
    }
}

// A round icon-only button on top of pictures.
#[allow(clippy::too_many_arguments)]
pub fn dot(
    ui: &Ui,
    c: Pos2,
    size: f32,
    ico: &str,
    label: &str,
    bg: Color32,
    ink: Color32,
    id: impl std::hash::Hash + std::fmt::Debug,
) -> Response {
    let r = Rect::from_center_size(c, Vec2::splat(size));
    let x = hit(ui, r, id, label);
    let h = warm(ui, &x);
    ui.painter().circle_filled(c, size / 2.0 * (1.0 + 0.06 * h), mix(bg, Color32::WHITE, 0.12 * h));
    if x.has_focus() {
        ui.painter().circle_stroke(c, size / 2.0 + 3.0, egui::Stroke::new(2.0, Color32::WHITE));
    }
    icon(ui.painter(), ico, c, size * 0.46, ink);
    x.on_hover_text(label)
}

// A title, a line of help and a switch; true when it was flipped.
pub fn toggle(ui: &mut Ui, t: &T, title: &str, help: &str, on: bool, enabled: bool) -> bool {
    let w = ui.available_width();
    let dimmed = if enabled { 1.0 } else { 0.5 };
    let g = lay(ui.painter(), help, St(13.0, REG, fade(t.ink2, dimmed)), w - 70.0, 0, Some(19.0));
    let (r, _) = ui.allocate_exact_size(vec2(w, g.size().y + 38.0), Sense::hover());
    let x =
        ui.interact(r, ui.scope_id().with(("toggle", title)), if enabled { Sense::click() } else { Sense::hover() });
    x.widget_info(|| WidgetInfo::selected(Role::CheckBox, enabled, on, title));
    if enabled && x.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let p = ui.painter();
    text(p, r.min + vec2(0.0, 8.0), Align2::LEFT_TOP, title, St(14.5, SEMI, fade(t.ink, dimmed)));
    p.galley(r.min + vec2(0.0, 29.0), g, t.ink2);
    let k = switch(ui.ctx(), x.id.with("on"), on, 0.16);
    let s = Rect::from_min_size(pos2(r.right() - 44.0, r.center().y - 12.0), vec2(42.0, 24.0));
    fill(p, s, 12.0, fade(mix(t.surface3, t.accent, k), dimmed));
    if on != (k > 0.5) || k < 1.0 {
        stroke(p, s, 12.0, 1.0, fade(t.line2, (1.0 - k) * dimmed));
    }
    let knob = pos2(egui::lerp(s.left() + 12.0..=s.right() - 12.0, k), s.center().y);
    p.circle_filled(knob, 8.5, fade(if t.dark || on { Color32::WHITE } else { t.ink3 }, dimmed));
    ring(p, &x, s, 12.0, t);
    x.clicked()
}

// One choice out of a few, with the marker gliding to the chosen one.
pub fn segments(ui: &mut Ui, t: &T, id: &str, items: &[(&str, Color32)], now: Option<usize>) -> Option<usize> {
    let st = |c| St(13.0, SEMI, c);
    let ws: Vec<f32> = items.iter().map(|i| width_of(ui.painter(), i.0, st(t.ink)) + 26.0).collect();
    let (r, _) = ui.allocate_exact_size(vec2(ws.iter().sum::<f32>() + 6.0, 36.0), Sense::hover());
    let p = ui.painter().clone();
    fill(&p, r, t.round(), t.surface2);
    let mut x0 = r.left() + 3.0;
    let mut boxes = vec![];
    for w in &ws {
        boxes.push(rr(x0, r.top() + 3.0, *w, r.height() - 6.0));
        x0 += w;
    }
    let base = ui.scope_id().with(id);
    if let Some(b) = now.and_then(|n| boxes.get(n)) {
        let l = glide(ui.ctx(), base.with("l"), b.left(), 20.0);
        let w = glide(ui.ctx(), base.with("w"), b.width(), 20.0);
        fill(&p, rr(l, b.top(), w, b.height()), t.round() - 2.0, t.surface3);
    }
    let mut out = None;
    for (i, b) in boxes.iter().enumerate() {
        let x = hit(ui, *b, (id, i), items[i].0);
        let on = now == Some(i);
        let c = if on { items[i].1 } else { mix(t.ink2, t.ink, warm(ui, &x)) };
        center_text(&p, *b, items[i].0, st(c));
        ring(&p, &x, *b, t.round() - 2.0, t);
        if x.clicked() {
            out = Some(i);
        }
    }
    out
}

// Text box; `icon` may be empty.
pub fn field(ui: &mut Ui, t: &T, id: &str, value: &mut String, hint: &str, width: f32, ico: &str) -> Response {
    let (r, _) = ui.allocate_exact_size(vec2(width, 38.0), Sense::hover());
    field_at(ui, t, r, id, value, hint, ico, false)
}

#[allow(clippy::too_many_arguments)]
pub fn field_at(
    ui: &mut Ui,
    t: &T,
    r: Rect,
    id: &str,
    value: &mut String,
    hint: &str,
    ico: &str,
    secret: bool,
) -> Response {
    let id = ui.scope_id().with(id);
    let focused = ui.memory(|m| m.has_focus(id));
    let k = switch(ui.ctx(), id.with("f"), focused, 0.14);
    let p = ui.painter().clone();
    fill(&p, r, t.round() - 1.0, t.surface2);
    stroke(&p, r, t.round() - 1.0, 1.0 + 0.6 * k, mix(t.line2, t.accent_hi, k));
    let mut left = r.left() + 12.0;
    if !ico.is_empty() {
        icon(&p, ico, pos2(left + 8.0, r.center().y), 16.0, t.ink3);
        left += 26.0;
    }
    let inner = Rect::from_min_max(pos2(left, r.top()), pos2(r.right() - 10.0, r.bottom()));
    edit_at(ui, t, inner, id, value, hint, 14.0, secret)
}

// Just the text being typed; the caller draws the box around it.
#[allow(clippy::too_many_arguments)]
pub fn edit_at(
    ui: &mut Ui,
    t: &T,
    inner: Rect,
    id: egui::Id,
    value: &mut String,
    hint: &str,
    size: f32,
    secret: bool,
) -> Response {
    let e = TextEdit::singleline(value)
        .id(id)
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .font(font(size, REG))
        .text_color(t.ink)
        .password(secret)
        .hint_text(egui::RichText::new(hint).font(font(size, REG)).color(t.ink3))
        .align(egui::Align2::LEFT_CENTER)
        .min_size(inner.size())
        .desired_width(inner.width());
    ui.place(inner, e)
}

pub fn area(ui: &mut Ui, t: &T, id: &str, value: &mut String, hint: &str, height: f32) -> Response {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let id = ui.scope_id().with(id);
    let k = switch(ui.ctx(), id.with("f"), ui.memory(|m| m.has_focus(id)), 0.14);
    fill(ui.painter(), r, t.round() - 1.0, t.surface2);
    stroke(ui.painter(), r, t.round() - 1.0, 1.0 + 0.6 * k, mix(t.line2, t.accent_hi, k));
    let inner = r.shrink2(vec2(12.0, 9.0));
    // Its own space, so what follows is placed below the box and not below the text in it.
    let mut own = ui.new_child(egui::UiBuilder::new().max_rect(inner));
    let e = TextEdit::multiline(value)
        .id(id)
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .font(font(14.0, REG))
        .text_color(t.ink)
        .hint_text(egui::RichText::new(hint).font(font(14.0, REG)).color(t.ink3))
        .desired_width(inner.width() - 8.0)
        .desired_rows(3);
    egui::ScrollArea::vertical().id_salt(id).max_height(inner.height()).show(&mut own, |ui| ui.add(e)).inner
}

// A drop-down; returns the newly chosen entry.
pub fn select(ui: &mut Ui, t: &T, id: &str, items: &[&str], now: usize, width: f32) -> Option<usize> {
    let (r, _) = ui.allocate_exact_size(vec2(width, 38.0), Sense::hover());
    select_at(ui, t, r, id, items, now)
}

pub fn select_at(ui: &mut Ui, t: &T, r: Rect, id: &str, items: &[&str], now: usize) -> Option<usize> {
    let label = items.get(now).copied().unwrap_or("");
    let x = hit(ui, r, id, label);
    let h = warm(ui, &x);
    let p = ui.painter();
    fill(p, r, t.round() - 1.0, mix(t.surface2, t.surface3, h));
    stroke(p, r, t.round() - 1.0, 1.0, t.line2);
    ring(p, &x, r, t.round() - 1.0, t);
    block(p, pos2(r.left() + 13.0, r.center().y - 9.0), r.width() - 42.0, 1, label, St(14.0, MED, t.ink));
    icon(p, "down", pos2(r.right() - 17.0, r.center().y), 15.0, t.ink2);
    let mut out = None;
    let frame = egui::Frame::NONE
        .fill(t.surface)
        .stroke(egui::Stroke::new(1.0, t.line2))
        .corner_radius(cr(t.round()))
        .inner_margin(5.0)
        .shadow(egui::Shadow { offset: [0, 10], blur: 28, spread: 0, color: black(0.4) });
    egui::Popup::menu(&x).frame(frame).gap(5.0).show(|ui| {
        ui.spacing_mut().item_spacing.y = 1.0;
        for (i, s) in items.iter().enumerate() {
            let (b, _) = ui.allocate_exact_size(vec2(r.width() - 12.0, 34.0), Sense::hover());
            let y = hit(ui, b, ("opt", i), s);
            let k = warm(ui, &y);
            let p = ui.painter();
            fill(p, b, t.round() - 3.0, fade(t.surface3, k));
            block(
                p,
                pos2(b.left() + 9.0, b.center().y - 9.0),
                b.width() - 36.0,
                1,
                s,
                St(14.0, MED, if i == now { t.accent_hi } else { t.ink }),
            );
            if i == now {
                icon(p, "check", pos2(b.right() - 15.0, b.center().y), 15.0, t.accent_hi);
            }
            if y.clicked() {
                out = Some(i);
                ui.close();
            }
        }
    });
    out
}

pub fn heading(ui: &mut Ui, t: &T, s: &str) {
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(vec2(w, 24.0), Sense::hover());
    text(ui.painter(), r.left_center(), Align2::LEFT_CENTER, s, St(14.5, BOLD, t.ink));
}

pub fn note(ui: &mut Ui, t: &T, s: &str) {
    para(ui, s, St(13.5, REG, t.ink2));
}

pub fn para(ui: &mut Ui, s: &str, f: St) {
    let g = lay(ui.painter(), s, f, ui.available_width(), 0, Some((f.0 * 1.48).round()));
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), g.size().y), Sense::hover());
    ui.painter().galley(r.min, g, f.2);
}

pub fn label(ui: &mut Ui, t: &T, s: &str) {
    para(ui, s, St(12.5, SEMI, t.ink2));
}

// Spinning arc while something loads.
pub fn spinner(p: &Painter, c: Pos2, r: f32, col: Color32) {
    let t = p.ctx().input(|i| i.time) as f32 * 5.0;
    let pts = (0..=20).map(|i| c + Vec2::angled(t + i as f32 * 0.22) * r).collect::<Vec<_>>();
    p.line(pts, egui::Stroke::new(2.0, col));
    p.ctx().request_repaint_after(std::time::Duration::from_millis(33));
}

// ---------- pictures ----------

// Stand-in for a missing or loading cover: the game's initials on a quiet panel.
pub fn blank(p: &Painter, t: &T, r: Rect, round: f32, name: &str) {
    fill(p, r, round, t.surface2);
    let s = (r.width().min(r.height()) * 0.3).clamp(11.0, 64.0);
    center_text(p, r, &crate::words::initials(name), St(s, WIDE, fade(t.ink3, 0.55)));
}

pub fn picture(p: &Painter, t: &T, shot: Option<Shot>, r: Rect, round: f32, name: &str) {
    if shot.is_none_or(|s| s.k < 1.0) {
        blank(p, t, r, round, name);
    }
    if let Some(s) = shot {
        tex(p, s.id, r, round, cover_uv(s.size, r), white(s.k));
    }
}

// What a hovered 3D card should do this frame.
#[derive(Clone, Copy, Default)]
pub struct Lean {
    pub hover: f32,
    pub rx: f32,
    pub ry: f32,
}

// Lean a card toward the pointer; it settles back when the pointer leaves.
pub fn lean(ui: &Ui, x: &Response, r: Rect, max: f32) -> Lean {
    let over = x.hovered();
    let (mut gx, mut gy) = (0.0, 0.0);
    if over {
        if let Some(q) = ui.ctx().pointer_latest_pos() {
            gy = ((q.x - r.center().x) / r.width() * 2.0).clamp(-1.0, 1.0) * max;
            gx = -((q.y - r.center().y) / r.height() * 2.0).clamp(-1.0, 1.0) * max;
        }
    }
    let on = over || x.has_focus();
    let c = ui.ctx();
    if calm() {
        return Lean { hover: if on { 1.0 } else { 0.0 }, rx: 0.0, ry: 0.0 };
    }
    Lean {
        hover: glide(c, x.id.with("lh"), if on { 1.0 } else { 0.0 }, 14.0),
        rx: glide(c, x.id.with("lx"), gx, 12.0),
        ry: glide(c, x.id.with("ly"), gy, 12.0),
    }
}

// A cover that really turns in space, with a shadow that grows as it lifts and light sliding over it.
// `shot` must have rounded corners cut in (Cut::Poster or Cut::Show).
pub fn card3d(p: &Painter, t: &T, shot: Option<Shot>, r: Rect, l: Lean, name: &str) {
    let h = l.hover;
    let round = r.width().max(r.height()) * 0.032;
    shadow(
        p,
        r.shrink(4.0 * h),
        6.0 + 14.0 * h,
        14.0 + 16.0 * h,
        black(if t.dark { 0.32 + 0.3 * h } else { 0.14 + 0.2 * h }),
    );
    let pose = Pose { rx: l.rx, ry: l.ry, lift: 42.0 * h, dist: 900.0, ..Pose::flat(r) };
    match shot {
        Some(s) if h > 0.002 || l.rx.abs() + l.ry.abs() > 0.002 => {
            if s.k < 1.0 {
                blank(p, t, r, round, name);
            }
            face(p, s.id, UV, &pose, 0.0, |_, _| white(s.k));
            sheen(p, &pose, r.width() / r.height(), l, 0.22 * h);
        }
        Some(s) => {
            if s.k < 1.0 {
                blank(p, t, r, round, name);
            }
            p.image(s.id, r, UV, white(s.k));
        }
        None => blank(p, t, r, round, name),
    }
}

// A band of light whose place follows the card's angle.
pub fn sheen(p: &Painter, pose: &Pose, aspect: f32, l: Lean, a: f32) {
    if a < 0.004 {
        return;
    }
    let at = 0.5 - l.ry * 2.2 + l.rx * 1.2;
    face(p, plate(p.ctx(), aspect), UV, pose, 0.6, |u, v| {
        let d = (u * 0.8 + v * 0.35 - at).abs() / 0.42;
        glow(Color32::WHITE, a * (1.0 - d).clamp(0.0, 1.0).powi(2))
    });
}

// Small coloured pill with a status name.
pub fn pill(p: &Painter, at: Pos2, s: &str, c: Color32, bg: Color32) -> Rect {
    let st = St(11.5, SEMI, c);
    let w = width_of(p, s, st) + 18.0;
    let r = Rect::from_min_size(at, vec2(w, 22.0));
    fill(p, r, 11.0, bg);
    center_text(p, r, s, st);
    r
}

// A green light that breathes while a game is running.
pub fn live(p: &Painter, c: Pos2, r: f32, col: Color32) {
    let t = p.ctx().input(|i| i.time);
    let k = if calm() { 0.5 } else { ((t * 2.4).sin() * 0.5 + 0.5) as f32 };
    p.circle_filled(c, r * (1.6 + 0.9 * k), fade(col, 0.28 * (1.0 - k)));
    p.circle_filled(c, r, col);
    p.ctx().request_repaint_after(std::time::Duration::from_millis(if calm() { 1000 } else { 50 }));
}

// Page tabs with counts: an underline (Marquee) or a pill (original) glides to the chosen one.
pub fn tabs(
    ui: &Ui,
    t: &T,
    at: Pos2,
    id: &str,
    items: &[(&str, Option<usize>)],
    now: Option<usize>,
) -> (Option<usize>, f32) {
    let p = ui.painter().clone();
    let base = ui.scope_id().with(id);
    let (h, pad) = if t.marquee { (40.0, 0.0) } else { (34.0, 14.0) };
    let mut x = at.x;
    let mut boxes = vec![];
    for (name, n) in items {
        let mut w = width_of(&p, name, St(14.5, SEMI, t.ink)) + pad * 2.0;
        if let Some(n) = n {
            w += width_of(&p, &n.to_string(), St(12.5, MED, t.ink)) + 7.0;
        }
        boxes.push(Rect::from_min_size(pos2(x, at.y), vec2(w, h)));
        x += w + if t.marquee { 28.0 } else { 6.0 };
    }
    let mut out = None;
    let hot: Vec<Response> =
        boxes.iter().enumerate().map(|(i, b)| hit(ui, b.expand2(vec2(6.0, 0.0)), (id, i), items[i].0)).collect();
    if let Some(b) = now.and_then(|n| boxes.get(n)) {
        let l = glide(ui.ctx(), base.with("l"), b.left(), 18.0);
        let w = glide(ui.ctx(), base.with("w"), b.width(), 18.0);
        if t.marquee {
            fill(&p, Rect::from_min_size(pos2(l, b.bottom() - 3.0), vec2(w, 3.0)), 1.5, t.accent_hi);
        } else {
            fill(&p, Rect::from_min_size(pos2(l, b.top()), vec2(w, h)), h / 2.0, fade(t.accent, 0.2));
            stroke(&p, Rect::from_min_size(pos2(l, b.top()), vec2(w, h)), h / 2.0, 1.0, fade(t.accent, 0.45));
        }
    }
    for (i, b) in boxes.iter().enumerate() {
        let on = now == Some(i);
        let c = if on { t.ink } else { mix(t.ink2, t.ink, warm(ui, &hot[i])) };
        let y = b.center().y;
        let r = text(&p, pos2(b.left() + pad, y), Align2::LEFT_CENTER, items[i].0, St(14.5, SEMI, c));
        if let Some(n) = items[i].1 {
            text(&p, pos2(r.right() + 7.0, y + 0.5), Align2::LEFT_CENTER, &n.to_string(), St(12.5, MED, t.ink3));
        }
        ring(&p, &hot[i], b.expand2(vec2(6.0, 0.0)), 7.0, t);
        if hot[i].clicked() {
            out = Some(i);
        }
    }
    (out, x)
}
