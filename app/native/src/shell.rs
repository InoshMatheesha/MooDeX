// shell.rs - The frame around every page: top bar or sidebar, window buttons, keys, notices and edges.

use crate::app::{App, Page, Tone, PAGES};
use crate::gfx::*;
use crate::kit::*;
use crate::theme::{black, fade, mix, white, T};
use egui::{
    pos2, vec2, Align2, Color32, Context, CursorIcon, Key, Modifiers, PointerButton, Rect, ResizeDirection, Sense,
    TextureHandle, TextureOptions, Ui, UiBuilder, ViewportCommand,
};
use std::cell::RefCell;
use std::collections::HashMap;

pub const BAR: f32 = 76.0;
pub const SIDE: f32 = 224.0;
// The band above a page of the original look: search at the left, window buttons at the right.
const STRIP: f32 = 58.0;

// egui's own widgets (text cursors, selections, scroll bars) in the theme's colours.
pub fn style(ctx: &Context, t: &T) {
    let t = *t;
    ctx.all_styles_mut(move |s| {
        let v = &mut s.visuals;
        v.dark_mode = t.dark;
        v.override_text_color = Some(t.ink);
        v.selection.bg_fill = fade(t.accent, 0.45);
        v.selection.stroke = egui::Stroke::new(1.0, t.ink);
        v.extreme_bg_color = t.surface2;
        v.panel_fill = t.bg;
        v.window_fill = t.surface;
        for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active] {
            w.bg_fill = t.ink3;
            w.fg_stroke.color = t.ink3;
        }
        s.interaction.selectable_labels = false;
        s.spacing.item_spacing = vec2(10.0, 10.0);
        let sc = &mut s.spacing.scroll;
        *sc = egui::style::ScrollStyle::floating();
        sc.bar_width = 8.0;
        sc.floating_width = 5.0;
        sc.bar_outer_margin = 3.0;
        sc.fade.strength = 0.0;
        s.scroll_animation = egui::style::ScrollAnimation::duration(0.22);
    });
}

thread_local! {
    static LOGOS: RefCell<HashMap<&'static str, TextureHandle>> = RefCell::new(HashMap::new());
}

pub fn logo(ctx: &Context, name: &'static str) -> Option<egui::TextureId> {
    LOGOS.with(|l| {
        let mut l = l.borrow_mut();
        if let Some(t) = l.get(name) {
            return Some(t.id());
        }
        let bytes: &[u8] = match name {
            "icon" => include_bytes!("../assets/img/icon.png"),
            "light" => include_bytes!("../assets/img/logo-wordmark-light.png"),
            _ => include_bytes!("../assets/img/logo-wordmark.png"),
        };
        let img = image::load_from_memory(bytes).ok()?.to_rgba8();
        let size = [img.width() as usize, img.height() as usize];
        let c = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
        let opt = TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..TextureOptions::LINEAR };
        let t = ctx.load_texture(name, c, opt);
        let id = t.id();
        l.insert(name, t);
        Some(id)
    })
}

impl App {
    pub fn shell(&mut self, ui: &mut Ui, full: Rect) {
        let area = if self.t.marquee {
            full
        } else {
            Rect::from_min_max(pos2(full.left() + SIDE, full.top() + STRIP), full.max)
        };
        let page = self.page;
        ui.scope_builder(UiBuilder::new().id_salt(("page", page, self.t.marquee)).max_rect(area), |ui| {
            ui.set_clip_rect(area);
            match (page, self.t.marquee) {
                (Page::Dash, true) => self.dash_marquee(ui, area),
                (Page::Dash, false) => self.dash_original(ui, area),
                (Page::Library, _) => self.shelf_page(ui, area, false),
                (Page::Pc, _) => self.shelf_page(ui, area, true),
                (Page::Discover, _) => self.discover_page(ui, area),
                (Page::Settings, _) => self.settings_page(ui, area),
            }
        });
        if self.t.marquee {
            self.top_bar(ui, full);
        } else {
            self.sidebar(ui, full);
        }
    }

    fn drag(&self, ui: &Ui, r: Rect) {
        let x = ui.interact(r, ui.scope_id().with("drag"), Sense::click_and_drag());
        if x.drag_started_by(PointerButton::Primary) {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
        }
        if x.double_clicked() {
            self.maximize(ui.ctx());
        }
    }

    fn maximize(&self, ctx: &Context) {
        let on = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        ctx.send_viewport_cmd(ViewportCommand::Maximized(!on));
    }

    // Minimise, maximise and close at the top right.
    fn window_buttons(&self, ui: &Ui, full: Rect, h: f32, ink: Color32) {
        let max = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
        let items = [("close", "Close"), (if max { "restore" } else { "max" }, "Maximize"), ("min", "Minimize")];
        for (i, (ico, name)) in items.into_iter().enumerate() {
            let r = rr(full.right() - 46.0 * (i as f32 + 1.0), full.top(), 46.0, h);
            let x = hit(ui, r, ("window", i), name);
            let k = warm(ui, &x);
            let red = i == 0;
            fill(
                ui.painter(),
                r,
                0.0,
                fade(if red { Color32::from_rgb(222, 52, 48) } else { self.t.ink3 }, k * if red { 1.0 } else { 0.25 }),
            );
            icon(ui.painter(), ico, r.center(), 15.0, if red { mix(ink, Color32::WHITE, k) } else { ink });
            if x.clicked() {
                match i {
                    0 => ui.ctx().send_viewport_cmd(ViewportCommand::Close),
                    1 => self.maximize(ui.ctx()),
                    _ => ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true)),
                }
            }
        }
    }

    fn top_bar(&mut self, ui: &mut Ui, full: Rect) {
        let t = self.t;
        let bar = rr(full.left(), full.top(), full.width(), BAR);
        // Clear over the dashboard's art, solid once content slides underneath.
        let over_art = self.page == Page::Dash && self.dash.as_ref().is_some_and(|d| d.stats.total > 0);
        let k = if over_art { smooth((self.scroll - 60.0) / 160.0) } else { 1.0 };
        let on_art = over_art && k < 0.5;
        fill(ui.painter(), bar, 0.0, fade(t.bg, 0.96 * k));
        if self.scroll > 2.0 {
            hairline(ui.painter(), bar.left(), bar.right(), bar.bottom(), fade(t.line, k));
        }
        self.drag(ui, bar);
        let ink = if on_art { Color32::WHITE } else { t.ink };
        let soft_ink = if on_art { white(0.86) } else { t.ink2 };
        let tight = full.width() < 1140.0;
        let pad = self.pad(full.width());
        let cy = bar.center().y;
        let mut x = full.left() + pad;
        if tight {
            if let Some(id) = logo(ui.ctx(), "icon") {
                ui.painter().image(id, rr(x, cy - 17.0, 34.0, 34.0), UV, Color32::WHITE);
            }
            x += 50.0;
        } else {
            let name = if on_art || t.dark { "dark" } else { "light" };
            if let Some(id) = logo(ui.ctx(), name) {
                ui.painter().image(id, rr(x, cy - 19.0, 146.0, 38.0), UV, Color32::WHITE);
            }
            x += 170.0;
        }
        // The marker slides from page to page.
        let mut boxes = vec![];
        for (_, name, _) in PAGES {
            let w = width_of(ui.painter(), name, St(14.0, SEMI, ink)) + if tight { 22.0 } else { 30.0 };
            boxes.push(rr(x, cy - 21.0, w, 42.0));
            x += w + 4.0;
        }
        let at = PAGES.iter().position(|p| p.0 == self.page).unwrap_or(0);
        let base = ui.scope_id().with("nav");
        let l = glide(ui.ctx(), base.with("l"), boxes[at].left(), 17.0);
        let w = glide(ui.ctx(), base.with("w"), boxes[at].width(), 17.0);
        let marker = rr(l, boxes[at].top(), w, boxes[at].height());
        let (pill, on_pill) =
            if on_art { (Color32::from_rgb(243, 245, 251), Color32::from_rgb(10, 14, 26)) } else { (t.ink, t.bg) };
        fill(ui.painter(), marker, 7.0, pill);
        for (i, (p, name, _)) in PAGES.into_iter().enumerate() {
            let hx = hit(ui, boxes[i], ("nav", i), name);
            let h = warm(ui, &hx);
            // Letters darken exactly where the marker is.
            let cover = (marker.intersect(boxes[i]).width().max(0.0) / boxes[i].width()).clamp(0.0, 1.0);
            center_text(ui.painter(), boxes[i], name, St(14.0, SEMI, mix(mix(soft_ink, ink, h), on_pill, cover)));
            ring(ui.painter(), &hx, boxes[i], 7.0, &t);
            if hx.clicked() {
                self.go(p);
            }
        }
        // One search bar in one place; it widens on the pages it filters.
        let right = full.right() - 146.0;
        let room = right - x - 14.0;
        let goal = match self.page {
            Page::Dash | Page::Settings => 220.0f32.min(room),
            _ => 340.0f32.min(room),
        };
        let goal = if goal < 150.0 { 42.0 } else { goal };
        let sw = glide(ui.ctx(), base.with("search"), goal, 14.0).min(room.max(42.0));
        if right - 42.0 > x {
            self.search_bar(ui, rr(right - sw, cy - 21.0, sw, 42.0), on_art);
        }
        self.window_buttons(ui, full, 34.0, soft_ink);
    }

    fn sidebar(&mut self, ui: &mut Ui, full: Rect) {
        let t = self.t;
        let side = rr(full.left(), full.top(), SIDE, full.height());
        fill(ui.painter(), side, 0.0, t.bg2);
        ui.painter().vline(side.right(), side.y_range(), egui::Stroke::new(1.0, t.line));
        self.drag(ui, rr(full.left(), full.top(), full.width(), STRIP));
        if let Some(id) = logo(ui.ctx(), if t.dark { "dark" } else { "light" }) {
            ui.painter().image(id, rr(side.left() + 22.0, side.top() + 22.0, 154.0, 40.0), UV, Color32::WHITE);
        }
        let bar_x = side.right() + 28.0;
        let bar_w = (full.right() - 158.0 - bar_x).min(460.0);
        self.search_bar(ui, rr(bar_x, full.top() + 12.0, bar_w, 40.0), false);
        let y = side.top() + 92.0;
        let at = PAGES.iter().position(|p| p.0 == self.page).unwrap_or(0);
        let my = glide(ui.ctx(), ui.scope_id().with("side-y"), y + at as f32 * 46.0, 18.0);
        let marker = rr(side.left() + 14.0, my, SIDE - 28.0, 42.0);
        fill(ui.painter(), marker, 10.0, fade(t.accent, 0.16));
        stroke(ui.painter(), marker, 10.0, 1.0, fade(t.accent, 0.36));
        for (i, (p, name, ico)) in PAGES.into_iter().enumerate() {
            let r = rr(side.left() + 14.0, y + i as f32 * 46.0, SIDE - 28.0, 42.0);
            let hx = hit(ui, r, ("nav", i), name);
            let h = warm(ui, &hx);
            fill(ui.painter(), r, 10.0, fade(t.surface2, h * if i == at { 0.0 } else { 1.0 }));
            let c = if i == at { t.accent_hi } else { mix(t.ink2, t.ink, h) };
            icon(ui.painter(), ico, pos2(r.left() + 22.0, r.center().y), 18.0, c);
            text(
                ui.painter(),
                pos2(r.left() + 44.0, r.center().y),
                Align2::LEFT_CENTER,
                name,
                St(14.0, SEMI, if i == at { t.ink } else { c }),
            );
            let n = match p {
                Page::Library => self.games.len(),
                Page::Pc => self.games.values().filter(|g| g.installed).count(),
                _ => 0,
            };
            if n > 0 {
                text(
                    ui.painter(),
                    pos2(r.right() - 12.0, r.center().y),
                    Align2::RIGHT_CENTER,
                    &n.to_string(),
                    St(12.0, REG, t.ink3),
                );
            }
            ring(ui.painter(), &hx, r, 10.0, &t);
            if hx.clicked() {
                self.go(p);
            }
        }
        // What is running now, always in sight.
        let live = self.games.values().find(|g| g.running_since.is_some()).cloned();
        if let Some(g) = live {
            let r = rr(side.left() + 14.0, side.bottom() - 74.0, SIDE - 28.0, 58.0);
            let hx = hit(ui, r, "live", &g.title);
            fill(ui.painter(), r, 10.0, mix(t.surface, t.surface2, warm(ui, &hx)));
            crate::kit::live(ui.painter(), pos2(r.left() + 18.0, r.top() + 21.0), 4.0, t.playing);
            block(
                ui.painter(),
                pos2(r.left() + 32.0, r.top() + 11.0),
                r.width() - 44.0,
                1,
                &g.title,
                St(13.0, SEMI, t.ink),
            );
            let c = crate::words::clock(g.running_since.as_deref());
            text(ui.painter(), pos2(r.left() + 32.0, r.top() + 32.0), Align2::LEFT_TOP, &c, St(12.0, REG, t.ink2));
            if hx.clicked() {
                self.open_game(g.id, None);
            }
        }
        self.window_buttons(ui, full, 34.0, t.ink2);
    }

    // Side margin of a page; narrower windows keep more room for content.
    pub fn pad(&self, w: f32) -> f32 {
        if w < 1140.0 {
            26.0
        } else {
            40.0
        }
    }

    // ---------- keys, edges, notices ----------

    pub fn keys(&mut self, ctx: &Context) {
        let pressed = |k| ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, k));
        if pressed(Key::K) || pressed(Key::F) {
            if self.sheets.is_empty() {
                self.search_key();
            }
            return;
        }
        for (k, p) in [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5].into_iter().zip(PAGES) {
            if pressed(k) && self.sheets.is_empty() {
                self.go(p.0);
            }
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) && !egui::Popup::is_any_open(ctx) {
            self.close_top();
        }
    }

    // A window without a frame still resizes from its edges.
    pub fn edges(&self, ctx: &Context, r: Rect) {
        if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
            return;
        }
        let Some(q) = ctx.pointer_hover_pos() else { return };
        let m = 5.0;
        let (l, rt, t, b) = (q.x < r.left() + m, q.x > r.right() - m, q.y < r.top() + m, q.y > r.bottom() - m);
        let (d, c) = match (l, rt, t, b) {
            (true, _, true, _) => (ResizeDirection::NorthWest, CursorIcon::ResizeNwSe),
            (_, true, _, true) => (ResizeDirection::SouthEast, CursorIcon::ResizeNwSe),
            (_, true, true, _) => (ResizeDirection::NorthEast, CursorIcon::ResizeNeSw),
            (true, _, _, true) => (ResizeDirection::SouthWest, CursorIcon::ResizeNeSw),
            (true, ..) => (ResizeDirection::West, CursorIcon::ResizeHorizontal),
            (_, true, ..) => (ResizeDirection::East, CursorIcon::ResizeHorizontal),
            (_, _, true, _) => (ResizeDirection::North, CursorIcon::ResizeVertical),
            (_, _, _, true) => (ResizeDirection::South, CursorIcon::ResizeVertical),
            _ => return,
        };
        ctx.set_cursor_icon(c);
        if ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(d));
        }
    }

    pub fn draw_toasts(&mut self, ctx: &Context, full: Rect) {
        let (now, t) = (self.now, self.t);
        self.toasts.retain(|x| now - x.born < f64::from(x.secs));
        if self.toasts.is_empty() {
            return;
        }
        let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("toasts")));
        let mut y = full.bottom() - 24.0;
        for x in self.toasts.iter().rev() {
            let age = (now - x.born) as f32;
            let k = if calm() { 1.0 } else { ease(age / 0.32) * smooth((x.secs - age) / 0.3) };
            let (c, ico) = match x.tone {
                Tone::Info => (t.accent_hi, "info"),
                Tone::Good => (t.ok, "check"),
                Tone::Bad => (t.bad, "flag"),
            };
            let g = lay(&p, &x.text, St(14.0, MED, fade(t.ink, k)), 360.0, 4, Some(20.0));
            let size = vec2(g.size().x + 60.0, g.size().y + 26.0);
            y -= size.y * k;
            let r = Rect::from_min_size(pos2(full.right() - 24.0 - size.x + 40.0 * (1.0 - k), y), size);
            shadow(&p, r, 10.0, 24.0, black(0.4 * k));
            fill(&p, r, t.round(), fade(mix(t.surface2, t.surface3, 0.4), k));
            stroke(&p, r, t.round(), 1.0, fade(t.line2, k));
            icon(&p, ico, pos2(r.left() + 24.0, r.top() + 23.0), 18.0, fade(c, k));
            p.galley(r.min + vec2(44.0, 13.0), g, t.ink);
            y -= 10.0 * k;
            let left = (x.secs - age).max(0.05);
            if age < 0.4 || left < 0.35 {
                ctx.request_repaint();
            } else {
                ctx.request_repaint_after(std::time::Duration::from_secs_f32(left - 0.3));
            }
        }
    }
}
