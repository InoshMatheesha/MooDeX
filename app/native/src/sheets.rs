// sheets.rs - Pop-ups: how they open, stack and close, and the smaller ones (match, pick, merge, import, confirm).

use crate::add_sheet::{AddSheet, PcSheet};
use crate::app::{App, Tone};
use crate::engine::{pick, Engine, Find};
use crate::error::{ApiError, ApiResult};
use crate::game_sheet::{DetailSheet, GameSheet, LaunchSheet};
use crate::gfx::*;
use crate::kit::Kind as Bk;
use crate::kit::*;
use crate::pics::Cut;
use crate::theme::{black, fade, mix, T};
use crate::words;
use camino::Utf8PathBuf;
use egui::{
    pos2, vec2, Align, Align2, Area, Context, Id, Key, Layout, Order, Rect, Response, ScrollArea, Sense, Ui, UiBuilder,
};
use moodex_core::{DuplicateCandidate, DuplicateReason, GameId, GamePatch, Status};
use moodex_library::{plan_import, GameView, ImportPlan};
use std::time::Duration;
use tokio::task::AbortHandle;

pub enum Kind {
    Game(Box<GameSheet>),
    Detail(Box<DetailSheet>),
    Launch(Box<LaunchSheet>),
    Add(AddSheet),
    AddPc(PcSheet),
    Match(GameId, Lookup),
    // Choose a game from the library: to crown it, or to open it.
    Pick(PickSheet),
    Twins(Option<Vec<DuplicateCandidate>>),
    V1(V1Sheet),
    Confirm(Ask),
}

// What a confirmed question does.
type Act = Box<dyn FnOnce(&mut App)>;

pub struct Ask {
    title: String,
    text: String,
    ok: String,
    danger: bool,
    act: Option<Act>,
}

pub struct Sheet {
    uid: u64,
    pub kind: Kind,
    born: f64,
    closing: Option<f64>,
    // Where the clicked card was, so its cover can fly into place.
    pub from: Option<Rect>,
    frames: u32,
    h: f32,
}

impl Sheet {
    pub fn game(&self) -> Option<(u64, GameId)> {
        match &self.kind {
            Kind::Game(g) if self.closing.is_none() => Some((self.uid, g.id)),
            _ => None,
        }
    }
}

// What a pop-up's content needs to know about it.
#[derive(Clone, Copy)]
pub struct Me {
    pub uid: u64,
    // The first moments, when the main field takes the keyboard.
    pub fresh: bool,
    // 0 to 1 while it opens.
    pub k: f32,
    pub from: Option<Rect>,
}

#[derive(Default)]
pub struct Lookup {
    pub q: String,
    pub list: Vec<Find>,
    pub note: String,
    task: Option<AbortHandle>,
    pub chosen: Option<usize>,
}

impl Lookup {
    // Stop looking and forget what was found.
    pub fn clear(&mut self) {
        if let Some(t) = self.task.take() {
            t.abort();
        }
        self.list.clear();
        self.note.clear();
        self.chosen = None;
    }
}

pub struct PickSheet {
    crown: bool,
    pub q: String,
    pub at: usize,
}

#[derive(Default)]
pub struct V1Sheet {
    plan: Option<Result<ImportPlan, String>>,
    ticks: Vec<bool>,
    busy: bool,
    err: String,
}

impl Kind {
    pub fn find() -> Self {
        Self::Pick(PickSheet { crown: false, q: String::new(), at: 0 })
    }
    pub fn goat() -> Self {
        Self::Pick(PickSheet { crown: true, q: String::new(), at: 0 })
    }
    pub fn add() -> Self {
        Self::Add(AddSheet::new())
    }
    pub fn add_pc() -> Self {
        Self::Add(AddSheet::from_pc())
    }
    pub fn detail(f: Find) -> Self {
        Self::Detail(Box::new(DetailSheet::new(f)))
    }

    fn lookup(&mut self) -> Option<&mut Lookup> {
        match self {
            Kind::Add(a) => Some(&mut a.look),
            Kind::AddPc(p) => Some(&mut p.look),
            Kind::Match(_, l) => Some(l),
            _ => None,
        }
    }

    fn title(&self) -> String {
        match self {
            // These draw their own heading.
            Kind::Game(_) | Kind::Detail(_) | Kind::Add(_) | Kind::AddPc(_) => String::new(),
            Kind::Pick(p) if !p.crown => String::new(),
            Kind::Launch(_) => "Launch settings".into(),
            Kind::Match(..) => "Match game and cover".into(),
            Kind::Pick(_) => "Choose your G.O.A.T.".into(),
            Kind::Twins(_) => "Possible duplicates".into(),
            Kind::V1(_) => "Import from MooDeX v1".into(),
            Kind::Confirm(a) => a.title.clone(),
        }
    }

    fn width(&self) -> f32 {
        match self {
            Kind::Game(_) => 1000.0,
            Kind::Add(_) | Kind::AddPc(_) => 960.0,
            Kind::Detail(_) | Kind::Twins(_) => 860.0,
            Kind::V1(_) => 760.0,
            Kind::Pick(p) if !p.crown => 700.0,
            Kind::Launch(_) => 580.0,
            Kind::Confirm(_) => 460.0,
            _ => 640.0,
        }
    }

    fn has_foot(&self) -> bool {
        !self.whole()
    }

    // Pop-ups that draw everything themselves, down to the bottom edge.
    fn whole(&self) -> bool {
        match self {
            Kind::Add(_) | Kind::AddPc(_) => true,
            Kind::Pick(p) => !p.crown,
            _ => false,
        }
    }
}

pub fn pair_key(c: &DuplicateCandidate) -> String {
    let (a, b) = (c.a.to_string(), c.b.to_string());
    if a < b {
        format!("{a}+{b}")
    } else {
        format!("{b}+{a}")
    }
}

// One row of a list: picture, two lines, and room for something on the right.
pub fn row(ui: &mut Ui, t: &T, id: impl std::hash::Hash + std::fmt::Debug, title: &str, on: bool) -> (Response, Rect) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 60.0), Sense::hover());
    let x = hit(ui, r, id, title);
    let h = warm(ui, &x);
    fill(ui.painter(), r, t.round() - 1.0, mix(fade(t.surface2, h), fade(t.accent, 0.22), if on { 1.0 } else { 0.0 }));
    if on {
        stroke(ui.painter(), r, t.round() - 1.0, 1.0, fade(t.accent_hi, 0.6));
    }
    ring(ui.painter(), &x, r.shrink(3.0), t.round() - 2.0, t);
    (x, r)
}

pub fn row_words(ui: &Ui, t: &T, r: Rect, title: &str, sub: &str, right: f32) {
    let w = r.width() - 104.0 - right;
    block(ui.painter(), pos2(r.left() + 92.0, r.top() + 11.0), w, 1, title, St(14.0, SEMI, t.ink));
    block(ui.painter(), pos2(r.left() + 92.0, r.top() + 32.0), w, 1, sub, St(12.5, REG, t.ink2));
}

fn thumb(r: Rect) -> Rect {
    rr(r.left() + 8.0, r.top() + 9.0, 74.0, 42.0)
}

impl App {
    // ---------- the stack ----------

    pub fn open(&mut self, kind: Kind) {
        self.open_from(kind, None);
    }

    pub fn open_from(&mut self, kind: Kind, from: Option<Rect>) {
        self.next_uid += 1;
        let uid = self.next_uid;
        let first = match &kind {
            Kind::Match(_, l) => Some((Some(l.q.clone()), None)),
            Kind::AddPc(p) => Some((None, Some(p.path.clone()))),
            _ => None,
        };
        if matches!(kind, Kind::Add(_)) {
            self.discover_entered();
        }
        let twins = matches!(kind, Kind::Twins(_));
        let v1 = matches!(kind, Kind::V1(_));
        let detail = if let Kind::Detail(d) = &kind { Some(d.find.game.id) } else { None };
        let game = if let Kind::Game(g) = &kind { Some(g.id) } else { None };
        self.sheets.push(Sheet { uid, kind, born: self.now, closing: None, from, frames: 0, h: 0.0 });
        if let Some((q, path)) = first {
            self.look_match(uid, q, path, 0);
        }
        if twins {
            self.load_twins(uid);
        }
        if v1 {
            self.load_v1(uid, None);
        }
        if let Some(id) = detail {
            self.load_detail(uid, id);
        }
        if let Some(id) = game {
            self.load_sessions(uid, id);
        }
    }

    pub fn kind_of(&mut self, uid: u64) -> Option<&mut Kind> {
        self.sheets.iter_mut().find(|s| s.uid == uid && s.closing.is_none()).map(|s| &mut s.kind)
    }

    pub fn close(&mut self, uid: u64) {
        let now = self.now;
        let mut left = None;
        if let Some(s) = self.sheets.iter_mut().find(|s| s.uid == uid && s.closing.is_none()) {
            s.closing = Some(now);
            if let Kind::Game(g) = &mut s.kind {
                left = Some((g.id, g.leaving()));
            }
        }
        if let Some((id, (title, notes))) = left {
            self.save_words(id, title, notes);
        }
    }

    pub fn close_top(&mut self) {
        if let Some(uid) = self.sheets.iter().rev().find(|s| s.closing.is_none()).map(|s| s.uid) {
            self.close(uid);
        }
    }

    pub fn ask(&mut self, title: &str, text: String, ok: &str, danger: bool, act: impl FnOnce(&mut App) + 'static) {
        self.open(Kind::Confirm(Ask { title: title.into(), text, ok: ok.into(), danger, act: Some(Box::new(act)) }));
    }

    pub fn draw_sheets(&mut self, ctx: &Context, full: Rect) {
        if self.sheets.is_empty() {
            return;
        }
        let mut list = std::mem::take(&mut self.sheets);
        let top = list.iter().rposition(|s| s.closing.is_none());
        let mut shut = vec![];
        for (i, s) in list.iter_mut().enumerate() {
            if self.draw_sheet(ctx, full, s, top == Some(i)) {
                shut.push(s.uid);
            }
        }
        // Anything opened while drawing goes on top.
        list.append(&mut self.sheets);
        self.sheets = list;
        for uid in shut {
            self.close(uid);
        }
        let (now, out) = (self.now, if calm() { 0.0 } else { 0.17 });
        self.sheets.retain(|s| !s.closing.is_some_and(|c| now - c >= out));
        ctx.request_repaint_after(Duration::from_millis(if self.sheets.iter().any(|s| s.closing.is_some()) {
            0
        } else {
            1000
        }));
    }

    fn draw_sheet(&mut self, ctx: &Context, full: Rect, s: &mut Sheet, top: bool) -> bool {
        let t = self.t;
        let out = s.closing.map_or(0.0, |c| since(ctx, c, 0.0, 0.16));
        let open = ease(since(ctx, s.born, 0.0, 0.3));
        let k = open * (1.0 - out);
        s.frames += 1;
        let me = Me { uid: s.uid, fresh: s.frames < 4, k: open, from: s.from };
        let mut shut = false;
        let area = Area::new(Id::unique(("sheet", s.uid)))
            .order(Order::Middle)
            .fixed_pos(full.min)
            .constrain(false)
            .movable(false)
            .fade_in(false)
            .show(ctx, |ui| {
                ui.set_clip_rect(full);
                if s.closing.is_some() {
                    ui.disable();
                    ui.visuals_mut().disabled_alpha = 1.0;
                }
                let back = ui.interact(full, ui.scope_id().with("back"), Sense::click_and_drag());
                ui.painter().rect_filled(full, 0.0, black(if t.dark { 0.68 } else { 0.45 } * k));
                if back.drag_started() && back.interact_pointer_pos().is_some_and(|q| q.y < full.top() + 60.0) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }
                shut |= back.clicked();

                let title = s.kind.title();
                let hero = title.is_empty();
                let w = s.kind.width().min(full.width() - 48.0);
                let head = if hero { 0.0 } else { 62.0 };
                let foot = if s.kind.has_foot() { 66.0 } else { 0.0 };
                let room = full.height() - 56.0 - head - foot;
                let body = if s.h > 0.0 {
                    glide(ctx, ui.scope_id().with("h"), s.h.min(room), 22.0)
                } else {
                    200.0f32.min(room)
                };
                let size = vec2(w, head + body + foot);
                let r =
                    Rect::from_center_size(full.center(), size).translate(vec2(0.0, 22.0 * (1.0 - open) + 8.0 * out));
                ui.set_opacity(if s.frames < 2 { 0.0 } else { k });
                let round = t.round() + 4.0;
                shadow(ui.painter(), r, 24.0, 60.0, black(0.55));
                fill(ui.painter(), r, round, t.surface);
                ui.interact(r, ui.scope_id().with("panel"), Sense::click());
                let inner = Rect::from_min_max(pos2(r.left(), r.top() + head), pos2(r.right(), r.top() + head + body));
                ui.scope_builder(UiBuilder::new().id_salt("body").max_rect(inner), |ui| {
                    ui.set_clip_rect(inner.intersect(full));
                    let o = ScrollArea::vertical().auto_shrink(false).max_height(inner.height()).show(ui, |ui| {
                        if hero {
                            shut |= self.sheet_body(ui, &mut s.kind, me);
                        } else {
                            let pad = egui::Margin { left: 24, right: 24, top: 2, bottom: 10 };
                            egui::Frame::NONE.inner_margin(pad).show(ui, |ui| {
                                ui.set_width(w - 48.0);
                                shut |= self.sheet_body(ui, &mut s.kind, me);
                            });
                        }
                    });
                    s.h = o.content_size.y;
                });
                if !hero {
                    block(
                        ui.painter(),
                        pos2(r.left() + 24.0, r.top() + 20.0),
                        w - 100.0,
                        1,
                        &title,
                        St(20.0, WIDE, t.ink),
                    );
                }
                if s.kind.has_foot() {
                    let f = Rect::from_min_max(
                        pos2(r.left() + 20.0, r.bottom() - foot),
                        pos2(r.right() - 20.0, r.bottom()),
                    );
                    hairline(ui.painter(), r.left(), r.right(), f.top(), t.line);
                    let b = UiBuilder::new().id_salt("foot").max_rect(f).layout(Layout::right_to_left(Align::Center));
                    ui.scope_builder(b, |ui| shut |= self.sheet_foot(ui, &mut s.kind, me));
                }
                let c = pos2(r.right() - 32.0, r.top() + 31.0);
                let (bg, ink) =
                    if hero && !s.kind.whole() { (black(0.55), egui::Color32::WHITE) } else { (t.surface2, t.ink2) };
                shut |= dot(ui, c, 34.0, "close", "Close", bg, ink, "x").clicked();
                stroke(ui.painter(), r, round, 1.0, t.line2);
            });
        if top {
            ctx.memory_mut(|m| m.set_modal_layer(area.response.layer_id));
        }
        shut && s.closing.is_none()
    }

    fn sheet_body(&mut self, ui: &mut Ui, kind: &mut Kind, me: Me) -> bool {
        match kind {
            Kind::Game(g) => self.game_body(ui, g, me),
            Kind::Detail(d) => self.detail_body(ui, d, me),
            Kind::Launch(l) => self.launch_body(ui, l, me),
            Kind::Add(a) => self.add_body(ui, a, me),
            Kind::AddPc(p) => self.pc_body(ui, p, me),
            Kind::Match(id, l) => self.match_body(ui, *id, l, me),
            Kind::Pick(p) if p.crown => self.pick_body(ui, p, me),
            Kind::Pick(p) => self.find_body(ui, p, me),
            Kind::Twins(list) => self.twins_body(ui, list, me),
            Kind::V1(v) => self.v1_body(ui, v, me),
            Kind::Confirm(a) => {
                para(ui, &a.text, St(14.5, REG, self.t.ink2));
                ui.add_space(8.0);
                false
            }
        }
    }

    // Right to left: the main action comes first.
    fn sheet_foot(&mut self, ui: &mut Ui, kind: &mut Kind, me: Me) -> bool {
        let t = self.t;
        match kind {
            Kind::Game(g) => self.game_foot(ui, g),
            Kind::Detail(d) => self.detail_foot(ui, d),
            Kind::Launch(l) => self.launch_foot(ui, l, me),
            Kind::Add(_) | Kind::AddPc(_) => false,
            Kind::Twins(_) => btn("Close").show(ui, &t).clicked(),
            Kind::Match(..) => btn("Cancel").show(ui, &t).clicked(),
            Kind::Pick(_) => {
                let mut shut = btn("Cancel").show(ui, &t).clicked();
                if self.games.values().any(|g| g.is_goat)
                    && btn("Clear G.O.A.T.").kind(Bk::Ghost).show(ui, &t).clicked()
                {
                    self.set_goat(None);
                    shut = true;
                }
                shut
            }
            Kind::V1(v) => self.v1_foot(ui, v, me),
            Kind::Confirm(a) => {
                let x = btn(&a.ok).kind(if a.danger { Bk::Danger } else { Bk::Primary }).show(ui, &t);
                if me.fresh {
                    x.request_focus();
                }
                let no = btn("Cancel").show(ui, &t).clicked();
                if x.clicked() {
                    if let Some(f) = a.act.take() {
                        f(self);
                    }
                }
                x.clicked() || no
            }
        }
    }

    // ---------- finding a game on RAWG ----------

    fn look_start(&mut self, uid: u64, note: &str, work: impl FnOnce(Engine) -> AbortHandle) {
        let eng = self.eng.clone();
        if let Some(l) = self.kind_of(uid).and_then(Kind::lookup) {
            if let Some(t) = l.task.take() {
                t.abort();
            }
            l.note = note.into();
            l.task = Some(work(eng));
        }
    }

    // Rank results against a title, or a title guessed from an exe.
    pub fn look_match(&mut self, uid: u64, q: Option<String>, path: Option<String>, wait: u64) {
        self.look_start(uid, "Searching...", |eng| {
            let e = eng.clone();
            let work = async move {
                tokio::time::sleep(Duration::from_millis(wait)).await;
                e.match_title(path, q).await
            };
            eng.run(work, move |a, _, r| {
                let Some(k) = a.kind_of(uid) else { return };
                let pc = matches!(k, Kind::AddPc(_));
                if let (Kind::AddPc(p), Ok((title, list))) = (&mut *k, &r) {
                    if p.title.is_empty() {
                        p.title = list.first().map_or_else(|| title.clone(), |f| f.game.name.clone());
                    }
                }
                let Some(l) = k.lookup() else { return };
                match r {
                    Ok((_, list)) => {
                        l.note = match (list.is_empty(), pc) {
                            (true, true) => "No RAWG match. It will be added with this title.",
                            (true, false) => "No matches. Try another search.",
                            (false, true) => "Pick the right one. The best match is first.",
                            (false, false) => "Best match first:",
                        }
                        .into();
                        l.chosen = (pc && !list.is_empty()).then_some(0);
                        l.list = list;
                    }
                    Err(e) => {
                        l.list.clear();
                        l.note =
                            if pc { format!("{} You can still add it with this title.", e.message) } else { e.message };
                    }
                }
            })
        });
    }

    pub fn look_search(&mut self, uid: u64, q: String) {
        self.look_start(uid, "Searching...", |eng| {
            let e = eng.clone();
            let work = async move {
                tokio::time::sleep(Duration::from_millis(300)).await;
                e.search(&q, 1).await
            };
            eng.run(work, move |a, _, r| {
                let Some(l) = a.kind_of(uid).and_then(Kind::lookup) else { return };
                match r {
                    Ok(f) => {
                        l.note = if f.list.is_empty() { "No results.".into() } else { String::new() };
                        l.chosen = Some(0);
                        l.list = f.list.into_iter().take(12).collect();
                    }
                    Err(e) => l.note = e.message,
                }
            })
        });
    }

    pub fn find_row(&mut self, ui: &mut Ui, f: &Find, on: bool, right: f32) -> (Response, Rect) {
        let t = self.t;
        let (x, r) = row(ui, &t, ("find", f.game.id), &f.game.name, on);
        let shot = self.pics.get(f.cover.as_deref(), Cut::Row);
        picture(ui.painter(), &t, shot, thumb(r), 5.0, &f.game.name);
        row_words(ui, &t, r, &f.game.name, &crate::discover::about(f), right);
        (x, r)
    }

    pub fn tag(&self, ui: &Ui, r: Rect, s: &str) {
        text(
            ui.painter(),
            pos2(r.right() - 14.0, r.center().y),
            Align2::RIGHT_CENTER,
            s,
            St(12.5, SEMI, self.t.accent_hi),
        );
    }

    fn match_body(&mut self, ui: &mut Ui, id: GameId, l: &mut Lookup, me: Me) -> bool {
        let t = self.t;
        let x = field(ui, &t, "q", &mut l.q, "Search RAWG", ui.available_width(), "search");
        if me.fresh {
            x.request_focus();
        }
        if x.changed() && !l.q.trim().is_empty() {
            let (uid, q) = (me.uid, l.q.trim().to_string());
            self.later(move |a| a.look_match(uid, Some(q), None, 300));
        }
        note(ui, &t, &l.note);
        let mut picked = None;
        for f in &l.list {
            let (x, r) = self.find_row(ui, f, false, 90.0);
            if self.owned(f.game.id).is_some() {
                self.tag(ui, r, "in library");
            }
            if x.clicked() {
                picked = Some(f.clone());
            }
        }
        let Some(f) = picked else { return false };
        let g = f.game;
        let p = GamePatch {
            cover_url: Some(g.background_image),
            rawg_id: Some(Some(g.id)),
            release_date: Some(crate::engine::release(g.released.as_deref())),
            genres: (!g.genres.is_empty()).then_some(g.genres),
            ..GamePatch::default()
        };
        self.patch(id, p);
        self.toast("Cover updated", Tone::Good);
        true
    }

    // Run something once this pop-up is back on the stack.
    pub fn later(&self, f: impl FnOnce(&mut App) + Send + 'static) {
        self.eng.post(move |a, _| f(a));
    }

    // ---------- choosing from the library ----------

    fn pick_body(&mut self, ui: &mut Ui, p: &mut PickSheet, me: Me) -> bool {
        let t = self.t;
        let (up, down, enter) = ui.input_mut(|i| {
            let none = egui::Modifiers::NONE;
            (i.consume_key(none, Key::ArrowUp), i.consume_key(none, Key::ArrowDown), i.key_pressed(Key::Enter))
        });
        let x = field(ui, &t, "q", &mut p.q, "Search your library", ui.available_width(), "search");
        // Asked before the box takes the keyboard back, which would hide the answer.
        let enter = enter && x.lost_focus();
        if me.fresh || enter {
            x.request_focus();
        }
        if x.changed() {
            p.at = 0;
        }
        let mut list = self.matching(&p.q);
        list.truncate(30);
        p.at = (p.at + usize::from(down)).saturating_sub(usize::from(up)).min(list.len().saturating_sub(1));
        if list.is_empty() {
            note(ui, &t, "No games found.");
            return false;
        }
        let typed = !p.q.trim().is_empty();
        let mut chosen = enter.then_some(p.at);
        for (i, g) in list.iter().enumerate() {
            let on = g.is_goat || (i == p.at && (typed || p.at > 0));
            let (x, r) = row(ui, &t, ("game", g.id), &g.title, on);
            if (up || down) && i == p.at {
                x.scroll_to_me(None);
            }
            let shot = self.pics.get(g.cover_key.as_deref(), Cut::Row);
            picture(ui.painter(), &t, shot, thumb(r), 5.0, &g.title);
            row_words(ui, &t, r, &g.title, &format!("{} played, {}", g.playtime, words::status(g.status)), 90.0);
            if g.is_goat {
                self.tag(ui, r, "current");
            }
            if x.clicked() {
                chosen = Some(i);
            }
        }
        let Some(g) = chosen.and_then(|i| list.get(i)) else { return false };
        self.set_goat(Some(g.id));
        true
    }

    // ---------- duplicates ----------

    fn load_twins(&mut self, uid: u64) {
        let lib = self.eng.library.clone();
        self.eng.run(async move { lib.duplicates().await }, move |a, _, r| match r {
            Ok(mut v) => {
                v.retain(|c| !a.prefs.not_duplicates.contains(&pair_key(c)));
                // At most 30 at a time; settling some reveals the rest.
                v.truncate(30);
                if let Some(Kind::Twins(l)) = a.kind_of(uid) {
                    *l = Some(v);
                }
            }
            Err(e) => a.toast_bad(e.to_string()),
        });
    }

    fn twins_body(&mut self, ui: &mut Ui, list: &mut Option<Vec<DuplicateCandidate>>, me: Me) -> bool {
        let t = self.t;
        note(
            ui,
            &t,
            "These look like the same game. Merging keeps one game's details, fills gaps from the other, and moves all \
             play sessions. Nothing changes unless you choose.",
        );
        let Some(v) = list else {
            note(ui, &t, "Comparing titles...");
            return false;
        };
        let mut dismissed = None;
        let mut any = false;
        for (i, c) in v.iter().enumerate() {
            let (Some(a), Some(b)) = (self.games.get(&c.a).cloned(), self.games.get(&c.b).cloned()) else { continue };
            any = true;
            let why = match &c.reason {
                DuplicateReason::SameTitle => "Same title".to_string(),
                DuplicateReason::SimilarTitle { score } => format!("Similar title ({:.0}%)", score * 100.0),
            };
            let w = ui.available_width();
            let (r, _) = ui.allocate_exact_size(vec2(w, 152.0), Sense::hover());
            fill(ui.painter(), r, t.round(), t.surface2);
            text(ui.painter(), r.min + vec2(16.0, 14.0), Align2::LEFT_TOP, &why, St(13.0, SEMI, t.ink2));
            let half = (w - 24.0) / 2.0;
            for (j, g) in [&a, &b].into_iter().enumerate() {
                let q = rr(r.left() + 8.0 + j as f32 * (half + 8.0), r.top() + 36.0, half, 60.0);
                let shot = self.pics.get(g.cover_key.as_deref(), Cut::Row);
                picture(ui.painter(), &t, shot, thumb(q), 5.0, &g.title);
                let mut sub = format!("{}, {}", g.playtime, words::count(g.play_count as usize, "session"));
                if g.installed {
                    sub.push_str(", installed");
                }
                row_words(ui, &t, q, &g.title, &sub, 0.0);
            }
            let mut bx = r.left() + 16.0;
            for (j, (name, keep, gone)) in [("Keep left", &a, &b), ("Keep right", &b, &a)].into_iter().enumerate() {
                let x = btn(name).icon("merge").small().at(ui, &t, pos2(bx, r.bottom() - 44.0), ("keep", i, j));
                bx = x.rect.right() + 8.0;
                if x.clicked() {
                    self.ask_merge(keep, gone, me.uid);
                }
            }
            if btn("Not duplicates")
                .kind(Bk::Ghost)
                .small()
                .at(ui, &t, pos2(bx, r.bottom() - 44.0), ("not", i))
                .clicked()
            {
                dismissed = Some(i);
            }
        }
        if !any {
            note(ui, &t, "No duplicate suggestions.");
        }
        if let Some(i) = dismissed {
            self.prefs.not_duplicates.insert(pair_key(&v.remove(i)));
            self.prefs.save();
            self.count_twins();
            let uid = me.uid;
            self.later(move |a| a.load_twins(uid));
        }
        false
    }

    fn ask_merge(&mut self, keep: &GameView, gone: &GameView, uid: u64) {
        let text =
            format!("Merge \"{}\" into \"{}\"? Its sessions move over and it is removed.", gone.title, keep.title);
        let (k, g) = (keep.id, gone.id);
        self.ask("Merge games?", text, "Merge", false, move |a| {
            let lib = a.eng.library.clone();
            a.eng.run(async move { lib.merge_games(k, g).await }, move |a, _, r| {
                if a.report(r.map_err(Into::into), "Merged").is_some() {
                    a.load_twins(uid);
                }
            });
        });
    }

    // ---------- import from v1 ----------

    fn load_v1(&mut self, uid: u64, path: Option<Utf8PathBuf>) {
        let dirs = self.eng.dirs.clone();
        let work = async move {
            let p = path
                .or_else(|| dirs.v1_file())
                .ok_or_else(|| ApiError::new("not_found", "No MooDeX v1 library was found."))?;
            let plan = tokio::task::spawn_blocking(move || plan_import(&p)).await;
            Ok(plan.map_err(|e| ApiError::new("error", e.to_string()))??)
        };
        self.eng.run(work, move |a, _, r: ApiResult<ImportPlan>| {
            if let Some(Kind::V1(v)) = a.kind_of(uid) {
                v.ticks = r.as_ref().map_or(vec![], |p| vec![false; p.merges.len()]);
                v.plan = Some(r.map_err(|e| e.message));
            }
        });
    }

    fn v1_body(&mut self, ui: &mut Ui, v: &mut V1Sheet, me: Me) -> bool {
        let t = self.t;
        let plan = match &v.plan {
            None => {
                note(ui, &t, "Reading your v1 library...");
                return false;
            }
            Some(Err(e)) => {
                para(ui, e, St(14.0, REG, t.bad));
                if btn("Choose file...").show(ui, &t).clicked() {
                    let uid = me.uid;
                    self.eng.run(pick("Choose games_data.json", "MooDeX v1 library", &["json"]), move |a, _, p| {
                        if p.is_some() {
                            a.load_v1(uid, p);
                        }
                    });
                }
                ui.add_space(6.0);
                return false;
            }
            Some(Ok(p)) => p,
        };
        if !v.err.is_empty() {
            para(ui, &v.err, St(14.0, REG, t.bad));
        }
        note(ui, &t, plan.source_path.as_str());
        let minutes: f64 = plan.games.iter().map(|g| g.minutes).sum();
        let facts = [
            (words::number(plan.games.len() as u64), "games"),
            (words::minutes(minutes), "of playtime"),
            (words::number(plan.merges.len() as u64), "proposed merges"),
            (words::number(plan.warnings.len() as u64), "warnings"),
        ];
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 58.0), Sense::hover());
        let mut x = r.left();
        for (n, name) in facts {
            let a = text(ui.painter(), pos2(x, r.top() + 2.0), Align2::LEFT_TOP, &n, St(22.0, HEAVY, t.ink));
            let b = text(ui.painter(), pos2(x, r.top() + 33.0), Align2::LEFT_TOP, name, St(13.0, REG, t.ink2));
            x = a.right().max(b.right()) + 36.0;
        }
        para(
            ui,
            "Nothing is changed until you press Import. Your v1 file is copied to games_data.v1.backup.json first and is \
             never modified. v1 playtime becomes one session per game, labelled as an imported estimate.",
            St(14.0, REG, t.ink2),
        );
        if !plan.merges.is_empty() {
            heading(ui, &t, "v1 stored PC games twice. Tick each pair to combine into one game:");
            if btn("Select all").small().show(ui, &t).clicked() {
                v.ticks.fill(true);
            }
            for (i, m) in plan.merges.iter().enumerate() {
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::hover());
                let x = hit(ui, r, ("merge", i), &m.title);
                let on = v.ticks.get(i).copied().unwrap_or(false);
                let p = ui.painter();
                fill(p, r, 7.0, fade(t.surface2, warm(ui, &x)));
                let b = rr(r.left() + 8.0, r.center().y - 9.0, 18.0, 18.0);
                fill(p, b, 5.0, if on { t.accent } else { t.surface3 });
                if on {
                    icon(p, "check", b.center(), 13.0, egui::Color32::WHITE);
                }
                ring(p, &x, r, 7.0, &t);
                let w = text(
                    p,
                    pos2(r.right() - 10.0, r.center().y),
                    Align2::RIGHT_CENTER,
                    &m.reason,
                    St(12.5, REG, t.ink3),
                );
                block(
                    p,
                    pos2(r.left() + 38.0, r.center().y - 9.0),
                    w.left() - r.left() - 50.0,
                    1,
                    &m.title,
                    St(14.0, MED, t.ink),
                );
                if x.clicked() {
                    if let Some(k) = v.ticks.get_mut(i) {
                        *k = !on;
                    }
                }
            }
            note(ui, &t, "Unticked pairs are imported as two separate games. Nothing is merged silently.");
        }
        heading(ui, &t, "Warnings");
        if plan.warnings.is_empty() {
            note(ui, &t, "No warnings.");
        }
        for w in &plan.warnings {
            note(ui, &t, &w.message);
        }
        false
    }

    fn v1_foot(&mut self, ui: &mut Ui, v: &mut V1Sheet, me: Me) -> bool {
        let t = self.t;
        let ready = matches!(v.plan, Some(Ok(_))) && !v.busy;
        if btn("Import").kind(Bk::Primary).enabled(ready).show(ui, &t).clicked() {
            if let Some(Ok(plan)) = &v.plan {
                v.busy = true;
                let ticked = plan.merges.iter().zip(&v.ticks).filter(|x| *x.1);
                let accepted = ticked.map(|(m, _)| (m.library_key.clone(), m.local_key.clone())).collect();
                let (lib, plan, uid) = (self.eng.library.clone(), plan.clone(), me.uid);
                self.eng.run(async move { lib.import_v1(plan, accepted).await }, move |a, _, r| match r {
                    Ok(r) => {
                        a.close(uid);
                        a.reload_all();
                        let games = words::count(r.imported, "game");
                        let more =
                            format!("{} merged, {} skipped, {} playtime estimates", r.merged, r.skipped, r.sessions);
                        a.toast(format!("Imported {games} ({more})"), Tone::Good);
                    }
                    Err(e) => {
                        if let Some(Kind::V1(v)) = a.kind_of(uid) {
                            v.busy = false;
                            v.err = e.to_string();
                        }
                    }
                });
            }
        }
        btn("Cancel").kind(Bk::Ghost).show(ui, &t).clicked()
    }

    pub fn open_match(&mut self, id: GameId) {
        let q = self.games.get(&id).map(|g| g.title.clone()).unwrap_or_default();
        self.open(Kind::Match(id, Lookup { q, ..Lookup::default() }));
    }

    pub fn status_index(s: Status) -> usize {
        words::STATUSES.iter().position(|x| *x == s).unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pair_has_one_key_in_either_order() {
        let (a, b) = (GameId::new(), GameId::new());
        let c = |a, b| DuplicateCandidate { a, b, reason: DuplicateReason::SameTitle };
        assert_eq!(pair_key(&c(a, b)), pair_key(&c(b, a)));
    }
}
