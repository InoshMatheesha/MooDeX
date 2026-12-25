// library.rs - My Library and My PC Games: one shelf, two filters, drawn only where it is on screen.

use crate::app::{App, Page};
use crate::gfx::*;
use crate::kit::*;
use crate::pics::Cut;
use crate::prefs::ViewPrefs;
use crate::sheets::Kind as SheetKind;
use crate::theme::{black, fade, mix};
use crate::words;
use egui::{pos2, vec2, Align2, Color32, Context, Id, Painter, Pos2, Rect, Ui, UiBuilder, Vec2};
use moodex_core::{GameFilter, GameId, SortOrder};
use moodex_library::GameView;
use std::collections::HashMap;
use std::time::Duration;

pub struct Shelf {
    pub view: ViewPrefs,
    pub query: String,
    pub ids: Vec<GameId>,
    pub loaded: bool,
    seq: u64,
    task: Option<tokio::task::AbortHandle>,
    // Where each card on screen is right now, relative to the top of the list.
    spots: HashMap<GameId, Spot>,
    entered: f64,
    changed: f64,
    twins: usize,
    twins_task: Option<tokio::task::AbortHandle>,
}

struct Spot {
    pos: Vec2,
    frame: u64,
    born: f64,
    delay: f32,
}

// Tells the page's scroll area to start from the top on its next frame.
pub fn to_top(ctx: &Context) {
    ctx.data_mut(|d| d.insert_temp(Id::unique("to-top"), true));
}

impl Shelf {
    pub fn new(view: ViewPrefs) -> Self {
        Self {
            view,
            query: String::new(),
            ids: vec![],
            loaded: false,
            seq: 0,
            task: None,
            spots: HashMap::new(),
            entered: 0.0,
            changed: 0.0,
            twins: 0,
            twins_task: None,
        }
    }
}

struct Grid {
    cols: usize,
    cw: f32,
    ch: f32,
    gap: f32,
    row: f32,
}

impl Grid {
    fn new(w: f32, marquee: bool) -> Self {
        let (min, gap, info, below) = if marquee { (188.0, 20.0, 50.0, 22.0) } else { (212.0, 16.0, 66.0, 16.0) };
        let cols = ((w + gap) / (min + gap)).floor().max(2.0);
        let cw = (w - gap * (cols - 1.0)) / cols;
        let ch = if marquee { cw * 4.0 / 3.0 } else { cw * 9.0 / 16.0 };
        Self { cols: cols as usize, cw, ch, gap, row: ch + info + below }
    }

    fn at(&self, i: usize) -> Vec2 {
        vec2((i % self.cols) as f32 * (self.cw + self.gap), (i / self.cols) as f32 * self.row)
    }

    fn height(&self, n: usize) -> f32 {
        n.div_ceil(self.cols) as f32 * self.row
    }

    // Which cards touch the part from `top` to `bottom`, with one spare row for keyboard steps.
    fn seen(&self, n: usize, top: f32, bottom: f32) -> std::ops::Range<usize> {
        let a = ((top / self.row).floor() - 1.0).max(0.0) as usize * self.cols;
        let b = ((bottom / self.row).ceil() + 1.0).max(0.0) as usize * self.cols;
        a.min(n)..b.min(n)
    }
}

impl App {
    pub fn shelf(&mut self, pc: bool) -> &mut Shelf {
        if pc {
            &mut self.pc
        } else {
            &mut self.library
        }
    }

    pub fn load_shelf(&mut self, pc: bool) {
        let lib = self.eng.library.clone();
        let s = self.shelf(pc);
        s.seq += 1;
        let seq = s.seq;
        if let Some(t) = s.task.take() {
            t.abort();
        }
        let q = s.query.trim().to_string();
        let filter = GameFilter { status: s.view.status, installed_only: pc, query: (!q.is_empty()).then_some(q) };
        let sort = s.view.sort;
        let task = self.eng.run(async move { lib.list_ids(filter, sort).await }, move |a, _, r| {
            let now = a.now;
            let s = a.shelf(pc);
            if s.seq != seq {
                return;
            }
            match r {
                Ok(ids) => {
                    if s.ids != ids {
                        s.changed = now;
                    }
                    s.ids = ids;
                    s.loaded = true;
                }
                Err(e) => a.toast_bad(format!("Could not load the library: {e}")),
            }
        });
        self.shelf(pc).task = Some(task);
        if !pc {
            self.count_twins();
        }
    }

    // Look for duplicates once changes have settled; it compares every pair of titles.
    pub fn count_twins(&mut self) {
        if let Some(t) = self.library.twins_task.take() {
            t.abort();
        }
        let lib = self.eng.library.clone();
        let work = async move {
            tokio::time::sleep(Duration::from_millis(700)).await;
            lib.duplicates().await
        };
        self.library.twins_task = Some(self.eng.run(work, |a, _, r| {
            let n = r.map_or(0, |v| {
                v.iter().filter(|c| !a.prefs.not_duplicates.contains(&crate::sheets::pair_key(c))).count()
            });
            a.library.twins = n;
        }));
    }

    pub fn shelf_entered(&mut self, p: Page) {
        let now = self.now;
        match p {
            Page::Library | Page::Pc => {
                let s = self.shelf(p == Page::Pc);
                s.entered = now;
                s.spots.clear();
            }
            Page::Discover => self.discover_entered(),
            _ => {}
        }
    }

    pub fn add_pressed(&mut self, pc: bool) {
        if pc {
            self.open(SheetKind::add_pc());
        } else {
            self.open(SheetKind::add());
        }
    }

    pub fn shelf_page(&mut self, ui: &mut Ui, area: Rect, pc: bool) {
        let t = self.t;
        let pad = if t.marquee { self.pad(area.width()) } else { 28.0 };
        let (x, w) = (area.left() + pad, area.width() - pad * 2.0);
        let mut s = std::mem::replace(self.shelf(pc), Shelf::new(ViewPrefs { status: None, sort: SortOrder::Title }));
        let mut reload = false;
        let mut add = false;

        // ---------- heading: title, order, add ----------
        let y = area.top() + if t.marquee { crate::shell::BAR + 14.0 } else { 10.0 };
        let title = if pc { "My PC Games" } else { "My Library" };
        let n = if s.loaded { words::count(s.ids.len(), "game") } else { String::new() };
        let head = self.page_head(ui, pos2(x, y), title, &n);
        let cy = y + head / 2.0;
        let label = if pc { "Add PC game" } else { "Add game" };
        let b = btn(label).icon("plus").kind(Kind::Primary);
        let bw = b.width(ui.painter());
        let r = b.at(ui, &t, pos2(x + w - bw, cy - 19.0), "add");
        add |= r.clicked();
        let sort_r = rr(r.rect.left() - 10.0 - 166.0, cy - 19.0, 166.0, 38.0);
        let names: Vec<&str> = words::SORTS.iter().map(|x| x.1).collect();
        let now = words::SORTS.iter().position(|x| x.0 == s.view.sort).unwrap_or(0);
        if let Some(i) = select_at(ui, &t, sort_r, "sort", &names, now) {
            s.view.sort = words::SORTS[i].0;
            reload = true;
        }

        // ---------- status tabs ----------
        let mut counts = [0usize; 5];
        for g in self.games.values().filter(|g| !pc || g.installed) {
            counts[0] += 1;
            if let Some(i) = words::STATUSES.iter().position(|x| *x == g.status) {
                counts[i + 1] += 1;
            }
        }
        let mut items = vec![("All", Some(counts[0]))];
        items.extend(words::STATUSES.iter().zip(&counts[1..]).map(|(st, n)| (words::status(*st), Some(*n))));
        let at = s.view.status.and_then(|v| words::STATUSES.iter().position(|x| *x == v)).map_or(0, |i| i + 1);
        let ty = y + head + if t.marquee { 12.0 } else { 14.0 };
        let (hit_tab, end) = tabs(ui, &t, pos2(x, ty), "tabs", &items, Some(at));
        if let Some(i) = hit_tab {
            s.view.status = if i == 0 { None } else { Some(words::STATUSES[i - 1]) };
            reload = true;
        }
        if !pc && s.twins > 0 {
            let name = format!("{} to review", words::count(s.twins, "possible duplicate"));
            let b = btn(&name).icon("merge").kind(Kind::Ghost).small();
            let bw = b.width(ui.painter());
            if x + w - bw > end && b.at(ui, &t, pos2(x + w - bw, ty + 4.0), "twins").clicked() {
                self.open(SheetKind::Twins(None));
            }
        }
        let top = ty + if t.marquee { 40.0 } else { 44.0 };
        if t.marquee {
            hairline(ui.painter(), x, x + w, top, t.line);
        }

        // ---------- cards ----------
        let list = Rect::from_min_max(pos2(area.left(), top + 1.0), area.max);
        if s.loaded && s.ids.is_empty() {
            add |= self.shelf_empty(ui, list, pc, s.view.status.is_some() || !s.query.trim().is_empty());
        } else {
            ui.scope_builder(UiBuilder::new().id_salt("list").max_rect(list), |ui| {
                ui.set_clip_rect(list.intersect(ui.clip_rect()));
                self.scroller(ui, list, |a, ui, o| {
                    let g = Grid::new(w, t.marquee);
                    let first = pos2(x, o.y + 24.0);
                    let clip = ui.clip_rect();
                    for i in g.seen(s.ids.len(), clip.top() - first.y, clip.bottom() - first.y) {
                        a.shelf_card(ui, &mut s, i, first, &g);
                    }
                    g.height(s.ids.len()) + 40.0
                });
            });
        }
        if s.spots.len() > 300 {
            let f = ui.ctx().cumulative_frame_nr();
            s.spots.retain(|_, p| p.frame + 2 > f);
        }
        if reload {
            to_top(ui.ctx());
            let v = s.view;
            if pc {
                self.prefs.pc = v;
            } else {
                self.prefs.library = v;
            }
        }
        *self.shelf(pc) = s;
        if reload {
            self.load_shelf(pc);
        }
        if add {
            self.add_pressed(pc);
        }
    }

    fn shelf_empty(&mut self, ui: &mut Ui, r: Rect, pc: bool, filtered: bool) -> bool {
        let t = self.t;
        let c = pos2(r.center().x, r.top() + r.height() * 0.34);
        let (a, b) = match (filtered, pc) {
            (true, _) => ("No matches", "Try a different filter or search."),
            (_, true) => ("No PC games yet", "Link a game's executable and MooDeX will track your real playtime."),
            _ => ("Your library is empty", "Add games from Discover, search RAWG, or add a PC game."),
        };
        centered(ui.painter(), c.x, c.y, 600.0, a, St(26.0, HEAVY, t.ink));
        centered(ui.painter(), c.x, c.y + 44.0, 460.0, b, St(15.0, REG, t.ink2));
        if filtered {
            return false;
        }
        let b = btn(if pc { "Add PC game" } else { "Add game" }).icon("plus").kind(Kind::Primary).h(44.0);
        let w = b.width(ui.painter());
        b.at(ui, &t, pos2(c.x - w / 2.0, c.y + 90.0), "empty-add").clicked()
    }

    fn shelf_card(&mut self, ui: &Ui, s: &mut Shelf, i: usize, first: Pos2, g: &Grid) {
        let id = s.ids[i];
        let Some(game) = self.games.get(&id).cloned() else { return };
        let ctx = ui.ctx();
        let (frame, now) = (ctx.cumulative_frame_nr(), self.now);
        let goal = g.at(i);
        let fresh = now - s.entered < 0.25 || now - s.changed < 0.25;
        let spot = s.spots.entry(id).or_insert(Spot { pos: goal, frame: 0, born: -9.0, delay: 0.0 });
        if spot.frame + 1 < frame || calm() {
            // Just came into view: take its place, arriving gently after a page or filter change.
            spot.pos = goal;
            spot.born = if fresh { now } else { -9.0 };
            let row = (goal.y + first.y - ui.clip_rect().top()).max(0.0) / g.row;
            spot.delay = 0.025 * (i % g.cols) as f32 + 0.06 * row;
        } else {
            // Cards that stay on the shelf glide to their new place.
            let dt = ctx.input(|i| i.stable_dt).min(0.05);
            let d = goal - spot.pos;
            if d.length() > 0.6 {
                spot.pos += d * (1.0 - (-dt * 15.0).exp());
                ctx.request_repaint();
            } else {
                spot.pos = goal;
            }
        }
        spot.frame = frame;
        let k = ease(since(ctx, spot.born, spot.delay, 0.36));
        let r = Rect::from_min_size(first + spot.pos + vec2(0.0, 26.0 * (1.0 - k)), vec2(g.cw, g.ch));
        let mut p = ui.painter().clone();
        p.multiply_opacity(k);
        if self.t.marquee {
            self.poster(ui, &p, r, &game);
        } else {
            self.plain_card(ui, &p, r, &game);
        }
    }

    fn poster(&mut self, ui: &Ui, p: &Painter, r: Rect, g: &GameView) {
        let t = self.t;
        let x = hit(ui, r, ("game", g.id), &format!("{}, {}, {}", g.title, words::status(g.status), g.playtime));
        if x.gained_focus() {
            x.scroll_to_me(None);
        }
        let play_id = ui.scope_id().with(("play", g.id));
        let on_play = g.installed && ui.ctx().read_response(play_id).is_some_and(|r| r.hovered() || r.has_focus());
        let mut l = lean(ui, &x, r, 0.24);
        if on_play {
            // The pointer is still over the card while it is on the card's Play button.
            l.hover = glide(ui.ctx(), x.id.with("lh"), 1.0, 14.0).max(l.hover);
        }
        let shot = self.pics.get(g.cover_key.as_deref(), Cut::Poster);
        card3d(p, &t, shot, r, l, &g.title);
        let pose = Pose { rx: l.rx, ry: l.ry, lift: 42.0 * l.hover, dist: 900.0, ..Pose::flat(r) };
        ring(p, &x, r, 8.0, &t);
        if g.is_goat {
            let c = pose.at(1.0 - 22.0 / r.width(), 22.0 / r.height(), 18.0 * l.hover);
            p.circle_filled(c, 14.0, crate::theme::GOLD);
            icon(p, "crown", c, 15.0, Color32::from_rgb(40, 26, 4));
        }
        let live_now = g.running_since.is_some();
        if g.installed && !live_now && (l.hover > 0.02 || x.has_focus()) {
            // Darken the foot of the card, then float Play above it.
            let a = l.hover;
            face(p, plate(p.ctx(), 0.75), UV, &pose, 0.8, |_, v| black(0.78 * a * smooth((v - 0.5) / 0.5)));
            let c = pose.at(0.5, 1.0 - 34.0 / r.height(), 30.0 * a);
            let b = Rect::from_center_size(c, vec2(r.width() - 28.0, 38.0));
            let y = ui.interact(b, play_id, egui::Sense::click());
            y.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Play {}", g.title)));
            if y.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let h = warm(ui, &y);
            fill(p, b, 7.0, fade(mix(t.accent, Color32::WHITE, 0.12 * h), a));
            let st = St(14.0, SEMI, fade(Color32::WHITE, a));
            let tw = width_of(p, "Play", st);
            icon(p, "play", pos2(c.x - tw / 2.0 - 2.0, c.y), 15.0, st.2);
            text(p, pos2(c.x - tw / 2.0 + 12.0, c.y), Align2::LEFT_CENTER, "Play", st);
            ring(p, &y, b, 7.0, &t);
            if y.clicked() {
                self.play(g.id);
            }
        }
        let y = r.bottom() + 11.0;
        block(p, pos2(r.left(), y), r.width(), 1, &g.title, St(14.0, SEMI, t.ink));
        let c = pos2(r.left() + 4.0, y + 29.0);
        if live_now {
            live(p, c, 3.5, t.playing);
            text(p, c + vec2(10.0, 0.0), Align2::LEFT_CENTER, "Playing now", St(12.5, MED, t.playing));
        } else {
            p.circle_filled(c, 3.5, t.status(g.status));
            text(p, c + vec2(10.0, 0.0), Align2::LEFT_CENTER, &g.playtime, St(12.5, REG, t.ink2));
        }
        if let Some(n) = g.rating {
            let w = 5.0 * 14.0;
            stars(p, pos2(r.right() - w + 3.0, c.y), 11.0, n, t.star, fade(t.ink3, 0.35));
        }
        if x.clicked() {
            self.open_game(g.id, Some(r));
        }
    }

    // The original look's card: landscape art on a panel, with Play always in reach.
    fn plain_card(&mut self, ui: &Ui, p: &Painter, pic: Rect, g: &GameView) {
        let t = self.t;
        let r = Rect::from_min_max(pic.min, pic.max + vec2(0.0, 66.0));
        let x = hit(ui, r, ("game", g.id), &format!("{}, {}, {}", g.title, words::status(g.status), g.playtime));
        if x.gained_focus() {
            x.scroll_to_me(None);
        }
        let h = warm(ui, &x);
        let up = vec2(0.0, -3.0 * h);
        let (r, pic) = (r.translate(up), pic.translate(up));
        shadow(p, r, 8.0, 18.0, black(0.4 * h));
        fill(p, r, 12.0, t.surface);
        let shot = self.pics.get(g.cover_key.as_deref(), Cut::Wide);
        let tall = Rect::from_min_max(pic.min, pic.max + vec2(0.0, 12.0));
        picture(&p.with_clip_rect(p.clip_rect().intersect(pic)), &t, shot, tall, 12.0, &g.title);
        stroke(p, r, 12.0, 1.0, mix(t.line, t.line2, h));
        ring(p, &x, r, 12.0, &t);
        pill(
            p,
            pic.min + vec2(9.0, 9.0),
            words::status(g.status),
            t.status(g.status),
            Color32::from_rgba_unmultiplied(10, 10, 14, 215),
        );
        if g.is_goat {
            icon(p, "crown", pos2(pic.right() - 20.0, pic.top() + 20.0), 18.0, crate::theme::GOLD);
        }
        let room = if g.installed { 58.0 } else { 26.0 };
        block(p, pos2(r.left() + 13.0, pic.bottom() + 13.0), r.width() - room, 1, &g.title, St(14.0, SEMI, t.ink));
        let live_now = g.running_since.is_some();
        let sub = if live_now { "Playing now".to_string() } else { g.playtime.clone() };
        let c = if live_now { t.playing } else { t.ink2 };
        block(p, pos2(r.left() + 13.0, pic.bottom() + 35.0), r.width() - room, 1, &sub, St(12.5, REG, c));
        if g.installed && !live_now {
            let c = pos2(r.right() - 28.0, pic.bottom() + 33.0);
            if dot(ui, c, 34.0, "play", &format!("Play {}", g.title), t.accent, Color32::WHITE, ("play", g.id))
                .clicked()
            {
                self.play(g.id);
            }
        }
        if x.clicked() {
            self.open_game(g.id, Some(pic));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_rows_on_screen_are_drawn() {
        let g = Grid::new(1260.0, true);
        assert_eq!(g.cols, 6);
        assert_eq!(g.seen(500, 0.0, 600.0).start, 0);
        assert!(g.seen(500, 0.0, 600.0).len() <= 24);
        let far = g.seen(500, 5000.0, 5600.0);
        assert!(far.start > 60 && far.end < 140, "{far:?}");
        assert_eq!(g.seen(3, 0.0, 600.0), 0..3);
        assert!(g.seen(0, 0.0, 600.0).is_empty());
        assert_eq!(g.at(7).y, g.row);
    }
}
