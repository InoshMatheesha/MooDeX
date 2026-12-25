// dash.rs - The Marquee dashboard in one window: last game, G.O.A.T. stage, totals, most and recently played.

use crate::app::{App, Page};
use crate::gfx::*;
use crate::kit::*;
use crate::pics::{drift, Cut};
use crate::sheets::Kind as SheetKind;
use crate::shell::BAR;
use crate::theme::{black, fade, glow, mix, white, GOLD, GOLD_HI, GOLD_LO};
use crate::words;
use egui::{pos2, vec2, Align2, Color32, Context, Id, Pos2, Rect, ScrollArea, Sense, Ui, Vec2};
use moodex_core::Status;
use moodex_library::{DashboardView, GameView};
use std::rc::Rc;
use std::time::Duration;

const NIGHT: Color32 = Color32::from_rgb(8, 10, 17);
// Below this height the page scrolls instead of shrinking further.
const LEAST: f32 = 560.0;

// Where everything goes, worked out from the window so nothing needs scrolling.
#[derive(Debug, Clone, Copy)]
struct Plan {
    // Bottom of the dark top part, and the line above the totals.
    top: f32,
    line: f32,
    // One card of the bottom row, and how many recent games fit beside the three most played.
    card: Vec2,
    recent: usize,
    // Width of the G.O.A.T. picture.
    goat: f32,
}

const GAP: f32 = 16.0;
const SPLIT: f32 = 44.0;
const SHELF_HEAD: f32 = 34.0;
const SHELF_WORDS: f32 = 58.0;
// Name and buttons under the G.O.A.T. picture.
const PLAQUE: f32 = 78.0;

fn plan(size: Vec2, pad: f32, shelf: bool) -> Plan {
    let inner = size.x - pad * 2.0;
    let want = (size.y * 0.244).clamp(140.0, 300.0);
    let n = ((inner - SPLIT + GAP) / (want + GAP)).round().clamp(5.0, 9.0);
    let cw = (inner - SPLIT - (n - 2.0) * GAP) / n;
    let card = vec2(cw, (cw * 9.0 / 16.0).min(size.y * 0.2));
    let top = if shelf { size.y - SHELF_HEAD - card.y - SHELF_WORDS - 20.0 } else { size.y - 10.0 };
    let line = top - 66.0;
    // Letters, picture and plaque share what is left under the bar.
    let ch = (line - BAR - PLAQUE - 26.0) / 1.3;
    let goat = (ch * 16.0 / 9.0).min(inner * 0.44).max(200.0);
    Plan { top, line, card, recent: n as usize - 3, goat }
}

impl App {
    // A scrolling page; `draw` gets the top-left corner and returns how tall the content is.
    pub fn scroller(&mut self, ui: &mut Ui, area: Rect, draw: impl FnOnce(&mut Self, &mut Ui, Pos2) -> f32) {
        let mut sc = ScrollArea::vertical().auto_shrink(false).max_height(area.height());
        if ui.ctx().data_mut(|d| d.remove_temp::<bool>(Id::unique("to-top"))).is_some() {
            sc = sc.vertical_scroll_offset(0.0);
        }
        let out = sc.show(ui, |ui| {
            let o = ui.max_rect().min;
            let h = draw(self, ui, o);
            ui.allocate_rect(rr(o.x, o.y, area.width(), h), Sense::hover());
        });
        self.scroll = out.state.clamped_offset().y;
    }

    // A clock for gentle movement: it runs while someone is there and eases to a stop when they leave.
    pub fn drift_clock(&self, ctx: &Context) -> f32 {
        let id = Id::unique("drift");
        let amp = glide(ctx, id.with("amp"), if self.alive(ctx) { 1.0 } else { 0.0 }, 1.6);
        let t: f32 = ctx.data_mut(|d| d.get_temp(id)).unwrap_or(0.0);
        if amp < 0.004 {
            return t;
        }
        let frame = ctx.cumulative_frame_nr();
        let seen: u64 = ctx.data_mut(|d| d.get_temp(id.with("frame"))).unwrap_or(0);
        let t = if seen == frame { t } else { t + ctx.input(|i| i.stable_dt).min(0.05) * amp };
        ctx.data_mut(|d| {
            d.insert_temp(id, t);
            d.insert_temp(id.with("frame"), frame);
        });
        ctx.request_repaint_after(Duration::from_millis(16));
        t
    }

    pub fn dash_marquee(&mut self, ui: &mut Ui, area: Rect) {
        let Some(d) = self.dash.clone() else {
            spinner(ui.painter(), area.center(), 14.0, self.t.ink3);
            return;
        };
        if d.stats.total == 0 {
            self.welcome(ui, area);
            return;
        }
        self.scroller(ui, area, |a, ui, o| {
            let pad = a.pad(area.width());
            let size = vec2(area.width(), area.height().max(LEAST));
            let shelf = !d.recently_played.is_empty() || !d.most_played.is_empty();
            let l = plan(size, pad, shelf);
            let top = rr(o.x, o.y, size.x, l.top);
            a.hero(ui, top, pad, &l, &d);
            a.goat_stage(ui, top, pad, &l, d.goat.as_ref());
            a.stat_strip(ui, pos2(o.x + pad, o.y + l.line + 14.0), size.x - pad * 2.0, &d);
            if shelf {
                a.shelf_row(ui, pos2(o.x + pad, o.y + l.top + 2.0), &l, &d);
            }
            size.y
        });
    }

    pub fn welcome(&mut self, ui: &mut Ui, area: Rect) {
        let t = self.t;
        let c = area.center();
        let k = self.enter(ui.ctx(), 0.05);
        ui.multiply_opacity(k);
        let y = c.y - 90.0 + 20.0 * (1.0 - k);
        centered(ui.painter(), c.x, y, 640.0, "Your library starts here", St(40.0, HEAVY, t.ink));
        centered(
            ui.painter(),
            c.x,
            y + 68.0,
            480.0,
            "Add a game from Discover, or link one from this PC to start recording real playtime.",
            St(16.0, REG, t.ink2),
        );
        let (a, b) =
            (btn("Find games").icon("discover").kind(Kind::Primary).h(46.0), btn("Add a PC game").icon("plus").h(46.0));
        let w = a.width(ui.painter()) + 12.0 + b.width(ui.painter());
        let x = a.at(ui, &t, pos2(c.x - w / 2.0, y + 140.0), "w1");
        if x.clicked() {
            self.go(Page::Discover);
        }
        if b.at(ui, &t, pos2(x.rect.right() + 12.0, y + 140.0), "w2").clicked() {
            self.open(SheetKind::add_pc());
        }
    }

    // ---------- hero ----------

    fn hero(&mut self, ui: &mut Ui, r: Rect, pad: f32, l: &Plan, d: &DashboardView) {
        let ctx = ui.ctx().clone();
        let pick = front(d);
        let p = ui.painter_at(r);
        fill(&p, r, 0.0, NIGHT);
        let clock = self.drift_clock(&ctx);
        let k = self.enter(&ctx, 0.0);
        let art = Rect::from_min_max(r.min, pos2(r.left() + r.width() * 0.68, r.bottom()));
        if let Some(s) = pick.and_then(|g| self.pics.get(g.cover_key.as_deref(), Cut::Full)) {
            // The art drifts like a held camera and melts into the stage beside it.
            let (mx, my) = self.pointer_pull(&ctx, art);
            let zoom = 1.06 + 0.05 * (1.0 - k) + 0.012 * (clock * 0.17).sin();
            let mut uv = cover_uv(s.size, art);
            // Keep faces in frame: wide windows trim more from the bottom than the top.
            uv = uv.translate(vec2(0.0, -uv.top() * 0.45));
            let uv = drift(uv, zoom, mx * 0.55 + (clock * 0.11).sin() * 0.3, my * 0.5 + (clock * 0.09).cos() * 0.3);
            sheet(
                &p,
                s.id,
                uv,
                |u, v| art.lerp_inside(vec2(u, v)),
                |u, _| white(s.k * (1.0 - smooth((u - 0.55) / 0.45))),
            );
        }
        // Darken where words sit: from the left, under the bar, and down into the page.
        grad(&p, art, false, &[(0.0, fade(NIGHT, 0.6)), (0.45, fade(NIGHT, 0.3)), (1.0, fade(NIGHT, 0.0))]);
        grad(&p, rr(r.left(), r.top(), r.width(), 130.0), true, &[(0.0, fade(NIGHT, 0.7)), (1.0, fade(NIGHT, 0.0))]);
        let low = Rect::from_min_max(pos2(r.left(), r.top() + BAR + (l.line - BAR) * 0.3), r.max);
        let end = if self.t.dark { self.t.bg } else { NIGHT };
        grad(&p, low, true, &[(0.0, fade(NIGHT, 0.0)), (0.6, fade(NIGHT, 0.74)), (1.0, end)]);

        let x = r.left() + pad;
        let strip = r.top() + l.line;
        let Some(g) = pick else { return };
        let g = self.games.get(&g.id).cloned().unwrap_or_else(|| Rc::new(g.clone()));
        let live_now = g.running_since.is_some();
        let small = l.line - BAR < 340.0;
        let bh = if small { 42.0 } else { 50.0 };
        let by = strip - if small { 18.0 } else { 28.0 } - bh;
        let k3 = self.enter(&ctx, 0.2);
        self.hero_buttons(ui, pos2(x, by + 14.0 * (1.0 - k3)), bh, k3, &g);
        let sub = if live_now {
            format!("{} so far.", g.playtime)
        } else {
            format!("{} so far. Marked as {}.", g.playtime, words::status(g.status))
        };
        let k2 = self.enter(&ctx, 0.14);
        text(&p, pos2(x, by - 18.0 + 10.0 * (1.0 - k2)), Align2::LEFT_BOTTOM, &sub, St(15.5, MED, white(0.86 * k2)));

        let width = r.width() - pad * 2.0 - l.goat - 60.0;
        let big = ((l.line - BAR) * 0.14).clamp(30.0, 84.0);
        let (galley, size) = title_fit(&p, &g.title, HEAVY, Color32::WHITE, width, big, 26.0);
        let top = by - 48.0 - galley.size().y;
        // Each line of the title rises into view behind its own edge.
        let line = (size * 1.02).round();
        for i in 0..galley.rows.len() {
            let ki = ease(since(&ctx, self.page_at, 0.05 + 0.09 * i as f32, 0.6));
            let ly = top + line * i as f32;
            let clip = Rect::from_min_max(pos2(r.left(), ly - size * 0.06), pos2(r.right(), ly + line + size * 0.12));
            let q = p.with_clip_rect(clip.intersect(p.clip_rect()));
            let shift = vec2(0.0, line * 0.9 * (1.0 - ki));
            galley_paint(&q, &galley, pos2(x, top) + shift, &|_| white(ki));
        }
        let greet = pos2(x, top - 10.0);
        let k1 = self.enter(&ctx, 0.0);
        if live_now {
            live(&p, pos2(x + 5.0, greet.y - 11.0), 5.0, self.t.playing);
            let s = format!("Playing now  {}", words::clock(g.running_since.as_deref()));
            text(&p, greet + vec2(22.0, 0.0), Align2::LEFT_BOTTOM, &s, St(15.5, SEMI, white(k1)));
        } else {
            let when = match words::ago(g.last_played.as_deref()).as_str() {
                "Never" => String::new(),
                "Today" => " You played this today.".into(),
                "Yesterday" => " You played this yesterday.".into(),
                w => format!(" You last played this {w}."),
            };
            text(
                &p,
                greet,
                Align2::LEFT_BOTTOM,
                &format!("{}{when}", words::greeting()),
                St(17.0, MED, white(0.86 * k1)),
            );
        }
    }

    fn hero_buttons(&mut self, ui: &mut Ui, at: Pos2, h: f32, k: f32, g: &Rc<GameView>) {
        let t = self.t;
        ui.scope(|ui| {
            ui.multiply_opacity(k);
            let mut x = at.x;
            if g.installed {
                let run = g.running_since.is_some();
                let b = btn(if run { "Running" } else { "Play" }).icon("play").kind(Kind::Primary).h(h).enabled(!run);
                let y = b.at(ui, &t, pos2(x, at.y), "hero-play");
                if y.clicked() {
                    self.play(g.id);
                }
                x = y.rect.right() + 12.0;
            }
            let y = btn("Game details").kind(Kind::Glass).h(h).at(ui, &t, pos2(x, at.y), "hero-more");
            if y.clicked() {
                self.open_game(g.id, None);
            }
        });
    }

    // Where the pointer is inside `r`, -1 to 1 both ways, smoothed; zero while it is elsewhere.
    fn pointer_pull(&self, ctx: &Context, r: Rect) -> (f32, f32) {
        let q = ctx.pointer_hover_pos().filter(|q| r.contains(*q) && self.sheets.is_empty());
        let (gx, gy) = q.map_or((0.0, 0.0), |q| {
            let v = (q - r.center()) / (r.size() / 2.0);
            (v.x.clamp(-1.0, 1.0), v.y.clamp(-1.0, 1.0))
        });
        let id = Id::unique(("pull", r.width() as i32, r.height() as i32));
        (glide(ctx, id.with("x"), gx, 3.2), glide(ctx, id.with("y"), gy, 3.2))
    }

    fn stat_strip(&mut self, ui: &mut Ui, at: Pos2, w: f32, d: &DashboardView) {
        let p = ui.painter().clone();
        let k = self.enter(ui.ctx(), 0.24);
        hairline(&p, at.x, at.x + w * k, at.y - 14.0, white(0.18));
        let s = &d.stats;
        let up = ease(since(ui.ctx(), self.page_at, 0.15, 1.1));
        let n = |v: usize| words::number((v as f32 * up).round() as u64);
        let hours = format!("{}h", words::number((s.total_minutes / 60.0 * f64::from(up)).round() as u64));
        let items = [
            (n(s.total), "games", None),
            (hours, "played", None),
            (n(s.playing), "playing", Some(Status::Playing)),
            (n(s.completed), "completed", Some(Status::Completed)),
            (n(s.backlog), "want to play", Some(Status::Backlog)),
            (n(s.dropped), "stopped", Some(Status::Dropped)),
        ];
        let gap = if w < 1000.0 { 22.0 } else { 36.0 };
        let mut x = at.x;
        for (i, (num, name, st)) in items.into_iter().enumerate() {
            let (f, g) = (St(23.0, HEAVY, Color32::WHITE), St(14.0, REG, white(0.8)));
            let wide = width_of(&p, &num, f) + 9.0 + width_of(&p, name, g);
            let r = rr(x - 8.0, at.y - 6.0, wide + 16.0, 44.0);
            let hx = hit(ui, r, ("stat", i), &format!("{num} {name}, show them"));
            let h = warm(ui, &hx);
            fill(&p, r, 7.0, white(0.1 * h));
            ring(&p, &hx, r, 7.0, &self.t);
            let b = text(&p, pos2(x, r.center().y), Align2::LEFT_CENTER, &num, St(f.0, f.1, white(k)));
            let c = st.map_or(white(0.8 * k), |s| mix(white(0.8 * k), self.t.status(s), h));
            text(&p, pos2(b.right() + 9.0, r.center().y + 2.0), Align2::LEFT_CENTER, name, St(g.0, g.1, c));
            if hx.clicked() {
                self.show_status(st);
            }
            x += wide + gap;
        }
    }

    pub fn show_status(&mut self, s: Option<Status>) {
        self.library.view.status = s;
        self.library.query.clear();
        self.load_shelf(false);
        self.go(Page::Library);
    }

    // ---------- the G.O.A.T. stage ----------

    fn goat_stage(&mut self, ui: &mut Ui, r: Rect, pad: f32, l: &Plan, g: Option<&GameView>) {
        let ctx = ui.ctx().clone();
        // Everything stays above the line over the totals.
        let p = ui.painter_at(Rect::from_min_max(r.min, pos2(r.right(), r.top() + l.line)));
        let clock = self.drift_clock(&ctx);
        let since_lit = self.page_at + 0.12;
        let on = |delay: f32, dur: f32| since(&ctx, since_lit, delay, dur);
        let open = ease(on(0.0, 0.9));

        let cw = l.goat;
        let ch = cw * 9.0 / 16.0;
        let cx = r.right() - pad - cw / 2.0 - 12.0;
        let masthead = mast(&p, cw * 0.96);
        let cap = masthead.1 * 0.74;
        // Letters, picture and plaque are centred together in the space they have.
        let whole = cap * 0.76 + ch + 18.0 + PLAQUE;
        let y0 = r.top() + BAR + ((l.line - BAR - whole) * 0.45).max(4.0);
        let cy = y0 + cap * 0.76 + ch / 2.0;
        let floor = cy + ch / 2.0 + 16.0;
        // Backdrop: the art itself, far out of focus, coming in from the right under warm light.
        let back = Rect::from_min_max(pos2(cx - cw * 0.85, r.top()), pos2(r.right(), r.top() + l.line));
        let tone = match g.and_then(|g| self.pics.get(g.cover_key.as_deref(), Cut::Wash)) {
            Some(s) => {
                let uv = drift(cover_uv(s.size, back), 1.25, (clock * 0.13).sin(), (clock * 0.1).cos());
                let a = 0.4 * s.k * open;
                let col = |u: f32, v: f32| white(a * smooth(u / 0.5) * (1.0 - smooth((v - 0.72) / 0.28)));
                sheet(&p, s.id, uv, |u, v| back.lerp_inside(vec2(u, v)), col);
                s.tone
            }
            None => GOLD,
        };
        light(
            &p,
            Rect::from_center_size(pos2(cx, cy - 10.0), vec2(cw * 1.9, ch * 2.3)),
            glow(mix(GOLD, tone, 0.35), 0.34 * open),
        );
        // Two spotlights cross behind the frame.
        for (side, phase) in [(-1.0f32, 0.0f32), (1.0, 2.1)] {
            let sway = (clock * 0.32 + phase).sin() * 0.05;
            let from = pos2(cx + side * cw * 0.62, y0 - 110.0);
            beam(&p, from, side * -0.32 + sway, floor - from.y + 30.0, cw * 0.36, glow(GOLD_HI, 0.12 * open));
        }
        // The floor catches the light.
        light(&p, Rect::from_center_size(pos2(cx, floor + 4.0), vec2(cw * 1.7, 90.0)), glow(GOLD, 0.3 * open));

        // Pointer turns the whole piece; without one it sways a little by itself.
        let hold = Rect::from_center_size(pos2(cx, cy), vec2(cw, ch));
        let reach = hold.expand2(vec2(cw * 0.5, ch * 0.45)).intersect(r);
        let q = ctx
            .pointer_hover_pos()
            .filter(|q| reach.contains(*q) && self.sheets.is_empty() && ui.clip_rect().contains(*q));
        let (gy, gx) = q.map_or((0.0, 0.0), |q| {
            (((q.x - cx) / cw * 2.0).clamp(-1.0, 1.0) * 0.3, -((q.y - cy) / ch * 2.0).clamp(-1.0, 1.0) * 0.2)
        });
        let id = Id::unique("stage");
        let ry = glide(&ctx, id.with("ry"), gy, 7.0) + (clock * 0.55).sin() * 0.075 + (1.0 - open) * 0.9;
        let rx = glide(&ctx, id.with("rx"), gx, 7.0) + (clock * 0.43).cos() * 0.022;
        let bob = (clock * 0.8).sin() * 3.0;
        let pose =
            Pose { c: pos2(cx, cy + bob + 30.0 * (1.0 - open)), size: vec2(cw, ch), rx, ry, lift: 0.0, dist: 1100.0 };

        // Gold letters stand behind the frame, like a magazine title behind its cover star.
        let (gal, size) = &masthead;
        let up = spring(on(0.12, 0.8));
        let at = pos2(cx - gal.size().x / 2.0 - ry * 46.0, y0 - size * 0.14 + (1.0 - up) * size * 0.9);
        let y1 = y0 + cap;
        let glint = (clock * 0.16).fract() * 2.2 - 0.6;
        let letters = up.clamp(0.0, 1.0);
        galley_paint(&p, gal, at, &|q| {
            let v = ((q.y - y0) / (y1 - y0)).clamp(0.0, 1.0);
            let base = if v < 0.45 { mix(GOLD_HI, GOLD, v / 0.45) } else { mix(GOLD, GOLD_LO, (v - 0.45) / 0.55) };
            let d = ((q.x - at.x) / gal.size().x - glint - v * 0.12).abs();
            fade(mix(base, Color32::WHITE, (1.0 - d / 0.1).clamp(0.0, 1.0) * 0.75), letters)
        });

        // Dust in the light, some of it in front of the frame.
        if !calm() && open > 0.5 {
            dust(&p, r, cx, cw, floor, clock, 0..18, open);
        }

        let shot = g.and_then(|g| self.pics.get(g.cover_key.as_deref(), Cut::Show));
        let aspect = 16.0 / 9.0;
        let slab = plate(&ctx, aspect);
        let framed = Pose { size: pose.size * 1.028, ..pose };
        // Mirror image on the polished floor.
        let mirror = |q: Pos2| pos2(q.x, floor + (floor - q.y) * 0.82 + 4.0);
        let sink = |v: f32| (1.0 - (1.0 - v) * 2.4).clamp(0.0, 1.0) * 0.2 * open;
        sheet(&p, slab, UV, |u, v| mirror(framed.at(u, v, 0.0)), |_, v| fade(GOLD_LO, sink(v)));
        if let Some(s) = shot {
            sheet(&p, s.id, UV, |u, v| mirror(pose.at(u, v, 0.0)), |_, v| white(sink(v) * s.k));
        }
        shadow(&p, rr(cx - cw * 0.46, floor - 8.0, cw * 0.92, 10.0), 4.0, 20.0, black(0.75 * open));

        // The frame has real thickness: slices of gold from back to front.
        const SLICES: usize = 12;
        for i in 0..SLICES {
            let k = i as f32 / (SLICES - 1) as f32;
            let c = mix(dim(GOLD_LO, 0.42), mix(GOLD_LO, GOLD, 0.35), k);
            face(&p, slab, UV, &framed, -26.0 * (1.0 - k), |_, _| fade(c, open));
        }
        let turn = 0.5 - ry * 1.6;
        face(&p, slab, UV, &framed, 0.2, |u, v| {
            let k = (1.0 - (u * 0.7 + v * 0.3 - turn).abs() * 2.2).clamp(0.0, 1.0);
            fade(mix(GOLD, GOLD_HI, k), open)
        });
        match (shot, g) {
            (Some(s), _) => {
                face(&p, slab, UV, &pose, 0.4, |_, _| fade(NIGHT, open));
                face(&p, s.id, UV, &pose, 0.6, |_, _| white(s.k * open));
            }
            (None, Some(g)) => {
                face(&p, slab, UV, &pose, 0.4, |_, _| fade(Color32::from_rgb(20, 24, 38), open));
                center_text(
                    &p,
                    Rect::from_center_size(pose.c, pose.size),
                    &words::initials(&g.title),
                    St(84.0, HEAVY, fade(GOLD, 0.7 * open)),
                );
            }
            (None, None) => {
                face(&p, slab, UV, &pose, 0.4, |_, _| fade(Color32::from_rgb(16, 19, 30), open));
                icon(&p, "crown", pose.c, 92.0, fade(GOLD, 0.8 * open));
            }
        }
        let hover = q.is_some_and(|q| hold.contains(q));
        let over = switch(&ctx, id.with("over"), hover, 0.25);
        let sweep = Lean { hover: 1.0, rx, ry: ry + ((clock * 0.22).fract() - 0.5) * 0.9 };
        sheen(&p, &pose, aspect, sweep, (0.16 + 0.16 * over) * open);
        if !calm() && open > 0.5 {
            dust(&p, r, cx, cw, floor, clock * 1.35 + 40.0, 18..26, open);
        }

        let hx = hit(ui, hold, "goat-art", g.map_or("Choose your G.O.A.T.", |g| g.title.as_str()));
        if hx.has_focus() {
            stroke(&p, hold.expand(14.0), 14.0, 2.0, GOLD_HI);
        }
        if hx.clicked() {
            match g {
                Some(g) => self.open_game(g.id, Some(hold)),
                None => self.open(SheetKind::goat()),
            }
        }
        self.goat_plaque(ui, rr(cx - cw / 2.0, floor + 12.0, cw, PLAQUE - 20.0), ease(on(0.35, 0.5)), g);
    }

    // The winner's name and record, engraved under its picture.
    fn goat_plaque(&mut self, ui: &mut Ui, r: Rect, k: f32, g: Option<&GameView>) {
        let t = self.t;
        let p = ui.painter().clone();
        ui.scope(|ui| {
            ui.multiply_opacity(k);
            let y = r.center().y - 21.0;
            let Some(g) = g else {
                let b = btn("Choose a game").icon("crown").kind(Kind::Gold).h(42.0);
                let bw = b.width(&p);
                if b.at(ui, &t, pos2(r.right() - bw, y), "goat-pick").clicked() {
                    self.open(SheetKind::goat());
                }
                let w = r.width() - bw - 16.0;
                block(&p, pos2(r.left(), r.top() + 6.0), w, 1, "Crown your favourite", St(19.0, HEAVY, white(k)));
                block(
                    &p,
                    pos2(r.left(), r.top() + 33.0),
                    w,
                    1,
                    "It takes the stage here.",
                    St(13.5, REG, white(0.8 * k)),
                );
                return;
            };
            let live = self.games.get(&g.id).cloned().unwrap_or_else(|| Rc::new(g.clone()));
            let run = live.running_since.is_some();
            let mut x = r.right() - 42.0;
            if dot(
                ui,
                pos2(x + 21.0, y + 21.0),
                42.0,
                "pencil",
                "Change your G.O.A.T.",
                white(0.12),
                Color32::WHITE,
                "goat-change",
            )
            .clicked()
            {
                self.open(SheetKind::goat());
            }
            // A narrow plaque keeps room for the name: the button shrinks to its symbol.
            let narrow = r.width() < 380.0;
            if live.installed && narrow {
                x -= 48.0;
                let ink = Color32::from_rgb(30, 22, 10);
                let b = dot(ui, pos2(x + 21.0, y + 21.0), 42.0, "play", "Play", GOLD, ink, "goat-play");
                if b.clicked() && !run {
                    self.play(live.id);
                }
            } else if live.installed {
                let b = btn(if run { "Running" } else { "Play" }).icon("play").kind(Kind::Gold).h(42.0).enabled(!run);
                x -= b.width(&p) + 10.0;
                if b.at(ui, &t, pos2(x, y), "goat-play").clicked() {
                    self.play(live.id);
                }
            }
            let w = x - r.left() - 16.0;
            icon(&p, "crown", pos2(r.left() + 9.0, r.top() + 17.0), 18.0, fade(GOLD, k));
            block(
                &p,
                pos2(r.left() + 26.0, r.top() + 5.0),
                w - 26.0,
                1,
                &live.title,
                St(if narrow { 15.0 } else { 19.0 }, HEAVY, white(k)),
            );
            // Facts that are true of this game, as many as fit.
            let all: f64 = self.games.values().map(|g| g.minutes).sum();
            let rank = 1 + self.games.values().filter(|o| o.minutes > live.minutes).count();
            let share = if all > 0.0 { live.minutes / all * 100.0 } else { 0.0 };
            let share = if share < 1.0 { "under 1%".to_string() } else { format!("{share:.0}%") };
            let mut facts = vec![format!("{} played", live.playtime)];
            if live.minutes > 0.0 {
                facts.push(format!("#{rank} most played"));
                facts.push(format!("{share} of all playtime"));
            }
            let mut fx = r.left();
            for (i, f) in facts.iter().enumerate() {
                let st = St(13.5, MED, fade(GOLD_HI, 0.92 * k));
                let wide = width_of(&p, f, st);
                if fx + wide > r.left() + w {
                    break;
                }
                if i > 0 {
                    p.vline(fx - 11.0, r.top() + 35.0..=r.top() + 48.0, egui::Stroke::new(1.0, fade(GOLD, 0.45 * k)));
                }
                text(&p, pos2(fx, r.top() + 33.0), Align2::LEFT_TOP, f, st);
                fx += wide + 22.0;
            }
        });
    }

    // ---------- rows ----------

    pub fn section(&self, ui: &Ui, at: Pos2, s: &str) -> f32 {
        text(ui.painter(), at, Align2::LEFT_TOP, s, St(if self.t.marquee { 17.0 } else { 16.0 }, WIDE, self.t.ink));
        at.y + 32.0
    }

    // Most played and recently played side by side along the bottom.
    fn shelf_row(&mut self, ui: &mut Ui, at: Pos2, l: &Plan, d: &DashboardView) {
        let step = l.card.x + GAP;
        let most = d.most_played.len().min(3);
        let x2 = if most > 0 { at.x + most as f32 * step - GAP + SPLIT } else { at.x };
        if most > 0 {
            self.section(ui, at, "Most played");
        }
        let all = d.stats.total_minutes.max(1.0);
        for (i, g) in d.most_played.iter().take(most).enumerate() {
            let r = Rect::from_min_size(pos2(at.x + i as f32 * step, at.y + SHELF_HEAD), l.card);
            self.front_card(ui, r, i, g, Some((i, (g.minutes / all) as f32)));
        }
        if !d.recently_played.is_empty() {
            self.section(ui, pos2(x2, at.y), "Recently played");
        }
        // The game that already fills the top is left out, unless it is the only one.
        let top = front(d).map(|g| g.id);
        let rest = d.recently_played.iter().filter(|g| Some(g.id) != top || d.recently_played.len() == 1);
        for (i, g) in rest.take(l.recent + 3 - most).enumerate() {
            let r = Rect::from_min_size(pos2(x2 + i as f32 * step, at.y + SHELF_HEAD), l.card);
            self.front_card(ui, r, 3 + i, g, None);
        }
    }

    // One game of the bottom row; `rank` is its place among the most played and its share of all playtime.
    fn front_card(&mut self, ui: &mut Ui, r: Rect, i: usize, g: &GameView, rank: Option<(usize, f32)>) {
        let t = self.t;
        let k = ease(since(ui.ctx(), self.page_at, 0.16 + 0.05 * i as f32, 0.5));
        let x = hit(ui, r, ("shelf", i), &format!("{}, {}", g.title, g.playtime));
        let l = lean(ui, &x, r, 0.2);
        let shot = self.pics.get(g.cover_key.as_deref(), Cut::Small);
        let up = r.translate(vec2(0.0, 22.0 * (1.0 - k)));
        ui.scope(|ui| {
            ui.multiply_opacity(k);
            let p = ui.painter().clone();
            card3d(&p, &t, shot, up, l, &g.title);
            ring(&p, &x, r, 8.0, &t);
            let words = match rank {
                Some((_, s)) if s >= 0.01 => format!("{}, {:.0}% of all playtime", g.playtime, s * 100.0),
                Some(_) => g.playtime.clone(),
                None => format!("{}, {}", words::ago(g.last_played.as_deref()), g.playtime),
            };
            block(&p, pos2(up.left(), up.bottom() + 9.0), up.width(), 1, &g.title, St(14.0, SEMI, t.ink));
            block(&p, pos2(up.left(), up.bottom() + 28.0), up.width(), 1, &words, St(12.5, REG, t.ink2));
            let Some((place, share)) = rank else { return };
            let bar = rr(up.left(), up.bottom() + 50.0, up.width(), 3.0);
            fill(&p, bar, 1.5, t.surface3);
            fill(&p, rr(bar.left(), bar.top(), (bar.width() * share * k).max(3.0), 3.0), 1.5, t.accent);
            // Place in the ranking, floating in front of the card.
            let badge = Pose { rx: l.rx, ry: l.ry, lift: 42.0 * l.hover, dist: 900.0, ..Pose::flat(up) };
            let c = badge.at(21.0 / up.width(), 21.0 / up.height(), 22.0 * l.hover);
            let medal = [GOLD, Color32::from_rgb(208, 216, 230), Color32::from_rgb(222, 150, 96)][place.min(2)];
            p.circle_filled(c, 13.0, medal);
            let dark = Color32::from_rgb(30, 22, 10);
            center_text(
                &p,
                Rect::from_center_size(c, vec2(26.0, 26.0)),
                &(place + 1).to_string(),
                St(12.5, HEAVY, dark),
            );
        });
        if x.clicked() {
            self.open_game(g.id, Some(r));
        }
    }
}

// The game that fills the top: running now, else played last.
fn front(d: &DashboardView) -> Option<&GameView> {
    d.playing_now.first().or(d.recently_played.first()).or(d.most_played.first()).or(d.goat.as_ref())
}

pub fn share_words(share: f32) -> String {
    let pct = share * 100.0;
    if pct < 1.0 {
        "Under 1% of all your playtime".into()
    } else {
        format!("{pct:.0}% of all your playtime")
    }
}

// "GOAT" laid out `w` wide, with its size.
fn mast(p: &egui::Painter, w: f32) -> (std::sync::Arc<egui::Galley>, f32) {
    let one = width_of(p, "GOAT", St(100.0, HEAVY, Color32::WHITE)).max(1.0);
    let size = (100.0 * w / one).round();
    (lay(p, "GOAT", St(size, HEAVY, Color32::WHITE), f32::INFINITY, 0, None), size)
}

// A cone of light from `from`, leaning by `a` radians.
fn beam(p: &egui::Painter, from: Pos2, a: f32, len: f32, wide: f32, c: Color32) {
    let id = soft(p.ctx());
    let dir = vec2(a.sin(), a.cos());
    let across = vec2(dir.y, -dir.x);
    // Only the middle column of the soft light is used, so the cone has soft sides and an even length.
    sheet(
        p,
        id,
        Rect::from_min_max(pos2(0.0, 0.5), pos2(1.0, 0.5001)),
        |u, v| from + dir * len * v + across * (u - 0.5) * (wide * (0.18 + 0.82 * v)),
        |_, v| c.gamma_multiply(smooth(v * 5.0) * (1.0 - v * 0.75)),
    );
}

// Specks rising slowly through the light; each index always follows the same path.
#[allow(clippy::too_many_arguments)]
fn dust(p: &egui::Painter, r: Rect, cx: f32, cw: f32, floor: f32, t: f32, which: std::ops::Range<u32>, a: f32) {
    let rnd = |i: u32, k: u32| {
        let h = i.wrapping_mul(0x9E37_79B9) ^ k.wrapping_mul(0x85EB_CA6B);
        let h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
        ((h ^ (h >> 12)) & 0xFFFF) as f32 / 65535.0
    };
    for i in which {
        let speed = 0.03 + 0.04 * rnd(i, 1);
        let life = (rnd(i, 2) + t * speed).fract();
        let x = cx + (rnd(i, 3) - 0.5) * cw * 1.7 + (t * (0.3 + rnd(i, 4) * 0.4) + rnd(i, 5) * 6.0).sin() * 14.0;
        let y = egui::lerp(floor..=r.top() + 20.0, life);
        let size = 5.0 + 9.0 * rnd(i, 6);
        let k =
            (life * 5.0).min((1.0 - life) * 3.0).clamp(0.0, 1.0) * (0.55 + 0.45 * (t * 1.7 + rnd(i, 7) * 6.0).sin());
        light(p, Rect::from_center_size(pos2(x, y), vec2(size, size)), glow(GOLD_HI, 0.85 * k * a));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_fits_in_one_window() {
        for (w, h) in
            [(960.0, 620.0), (1100.0, 700.0), (1340.0, 820.0), (1536.0, 824.0), (1707.0, 1019.0), (2560.0, 1392.0)]
        {
            let pad = if w < 1140.0 { 26.0 } else { 40.0 };
            let l = plan(vec2(w, h), pad, true);
            let n = (l.recent + 3) as f32;
            let row = n * l.card.x + (n - 2.0) * GAP + SPLIT;
            assert!((row - (w - pad * 2.0)).abs() < 0.5, "row fills the width at {w}x{h}");
            assert!(l.top + 2.0 + SHELF_HEAD + l.card.y + SHELF_WORDS <= h, "row ends inside {w}x{h}");
            assert!(l.card.x >= 140.0 && l.recent >= 2, "{l:?}");
            let stage = l.goat * 9.0 / 16.0 * 1.3 + PLAQUE + 18.0;
            assert!(stage <= l.line - BAR, "stage fits at {w}x{h}: {l:?}");
        }
    }

    #[test]
    fn small_shares_are_worded_honestly() {
        assert_eq!(share_words(0.004), "Under 1% of all your playtime");
        assert_eq!(share_words(0.254), "25% of all your playtime");
    }
}
