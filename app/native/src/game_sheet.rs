// game_sheet.rs - The game pop-up, launch settings, and the details of a game found on RAWG.

use crate::app::{App, Tone};
use crate::engine::{pick, Find};
use crate::gfx::*;
use crate::kit::Kind as Bk;
use crate::kit::*;
use crate::pics::{Cut, Shot};
use crate::sheets::{Kind, Me};
use crate::theme::{fade, mix, white, T};
use crate::words;
use egui::{pos2, vec2, Align2, Color32, Key, Pos2, Rect, Sense, TextEdit, Ui, UiBuilder};
use moodex_core::{GameId, GamePatch, Install, LaunchTarget, Rating, SessionRecord, Status};
use moodex_library::GameView;
use moodex_rawg::RawgGameDetail;

const HERO: f32 = 300.0;
const NIGHT: Color32 = Color32::from_rgb(8, 10, 17);

pub struct GameSheet {
    pub id: GameId,
    title: String,
    editing: bool,
    notes: String,
    // When the notes were last typed in, until they are saved.
    typed: Option<f64>,
    sessions: Option<Result<Vec<SessionRecord>, String>>,
    all: bool,
}

impl GameSheet {
    // Text not yet saved: (title, notes).
    pub fn leaving(&mut self) -> (Option<String>, Option<String>) {
        let t = std::mem::take(&mut self.editing).then(|| self.title.clone());
        let n = self.typed.take().map(|_| self.notes.clone());
        (t, n)
    }
}

pub struct LaunchSheet {
    id: GameId,
    how: usize,
    target: String,
    args: String,
    detect: String,
    err: String,
}

pub struct DetailSheet {
    pub find: Find,
    info: Option<Result<RawgGameDetail, String>>,
    status: usize,
}

impl DetailSheet {
    pub fn new(find: Find) -> Self {
        Self { find, info: None, status: 2 }
    }
}

// Artwork shown whole on the right, melting into a blurred copy of itself behind the title.
fn banner(ui: &Ui, t: &T, r: Rect, full: Option<Shot>, wash: Option<Shot>, me: Me, name: &str) {
    let p = ui.painter_at(r);
    let base = mix(NIGHT, t.surface, if t.dark { 0.25 } else { 0.0 });
    let round = t.round() + 4.0;
    p.rect_filled(r, egui::CornerRadius { nw: round as u8, ne: round as u8, sw: 0, se: 0 }, base);
    if let Some(s) = wash {
        tex_top(&p, s.id, r, round, round, cover_uv(s.size, r), white(0.5 * s.k));
    }
    let aspect = full.map_or(16.0 / 9.0, |s| (s.size.x / s.size.y).clamp(1.2, 2.2));
    let w = (r.height() * aspect).min(r.width() * 0.68);
    let place = Rect::from_min_max(pos2(r.right() - w, r.top()), r.max);
    match full {
        Some(s) => {
            // The clicked card's cover flies from where it was into its place here.
            let k = me.from.map_or(1.0, |_| me.k);
            let at = me.from.map_or(place, |f| {
                Rect::from_min_max(f.min + (place.min - f.min) * k, f.max + (place.max - f.max) * k)
            });
            let q = if k < 1.0 { ui.painter().clone().with_clip_rect(ui.ctx().content_rect()) } else { p.clone() };
            // The left part turns see-through as it lands; the right part keeps the sheet's rounded corner.
            let uv = cover_uv(s.size, at);
            let melt = smooth((k - 0.5) * 2.0);
            let cut = |r: Rect, f: f32| pos2(r.left() + r.width() * f, r.top());
            let (a, b) = (
                Rect::from_min_max(at.min, pos2(cut(at, 0.5).x, at.bottom())),
                Rect::from_min_max(cut(at, 0.5), at.max),
            );
            let (ua, ub) = (
                Rect::from_min_max(uv.min, pos2(cut(uv, 0.5).x, uv.bottom())),
                Rect::from_min_max(cut(uv, 0.5), uv.max),
            );
            sheet(&q, s.id, ua, |u, v| a.lerp_inside(vec2(u, v)), |u, _| white(s.k * (1.0 - melt * (1.0 - smooth(u)))));
            tex_top(&q, s.id, b, 0.0, 10.0 + (round - 10.0) * k, ub, white(s.k));
        }
        None => {
            let c = pos2(place.center().x, r.center().y);
            text(&p, c, Align2::CENTER_CENTER, &words::initials(name), St(84.0, HEAVY, white(0.18)));
        }
    }
    let k = if me.from.is_some() { smooth((me.k - 0.6) / 0.4) } else { 1.0 };
    if full.is_some() {
        // Darkest behind the title; the narrow strip at the top starts after the rounded corner.
        let (x0, x1, y) = (r.left(), r.left() + r.width() * 0.72, r.top() + round);
        let dark = |f: f32| fade(base, if f < 0.5 { 0.6 - 0.4 * f } else { 0.8 - 0.8 * f } * k);
        let f = round / (x1 - x0);
        // The corner itself follows the curve.
        let corner = Rect::from_min_max(r.min, pos2(x0 + round, y));
        let curve = egui::CornerRadius { nw: round as u8, ..egui::CornerRadius::ZERO };
        p.with_clip_rect(corner.intersect(p.clip_rect())).rect_filled(r, curve, dark(f / 2.0));
        grad(
            &p,
            Rect::from_min_max(pos2(x0, y), pos2(x1, r.bottom())),
            false,
            &[(0.0, dark(0.0)), (0.5, dark(0.5)), (1.0, dark(1.0))],
        );
        let top = Rect::from_min_max(pos2(x0 + round, r.top()), pos2(x1, y));
        grad(&p, top, false, &[(0.0, dark(f)), (0.5, dark(0.5 + f / 2.0)), (1.0, dark(1.0))]);
    }
    let low = Rect::from_min_max(pos2(r.left(), r.bottom() - 130.0), r.max);
    grad(&p, low, true, &[(0.0, fade(NIGHT, 0.0)), (1.0, fade(NIGHT, 0.72 * k))]);
}

impl App {
    pub fn open_game(&mut self, id: GameId, from: Option<Rect>) {
        let Some(g) = self.games.get(&id) else { return };
        let s = GameSheet {
            id,
            title: g.title.clone(),
            editing: false,
            notes: g.notes.clone(),
            typed: None,
            sessions: None,
            all: false,
        };
        self.open_from(Kind::Game(Box::new(s)), from);
    }

    pub fn load_sessions(&mut self, uid: u64, id: GameId) {
        let lib = self.eng.library.clone();
        self.eng.run(async move { lib.sessions(id).await }, move |a, _, r| {
            if let Some(Kind::Game(g)) = a.kind_of(uid) {
                g.sessions = Some(r.map_err(|e| e.to_string()));
            }
        });
    }

    // Playtime moved on: read the sessions of the open game again.
    pub fn reload_open_game(&mut self) {
        let open: Vec<(u64, GameId)> = self.sheets.iter().filter_map(|s| s.game()).collect();
        for (uid, id) in open {
            self.load_sessions(uid, id);
        }
    }

    pub fn save_words(&mut self, id: GameId, title: Option<String>, notes: Option<String>) {
        let Some(g) = self.games.get(&id) else { return };
        let title = title.map(|t| t.trim().to_string()).filter(|t| !t.is_empty() && *t != g.title);
        let notes = notes.filter(|n| *n != g.notes);
        if title.is_some() || notes.is_some() {
            self.patch(id, GamePatch { title, notes, ..GamePatch::default() });
        }
    }

    // On the way out there is no next frame, so wait for the last words to be written.
    pub fn save_open_game(&mut self) {
        for s in &mut self.sheets {
            let Kind::Game(g) = &mut s.kind else { continue };
            let (id, (title, notes)) = (g.id, g.leaving());
            let title = title.filter(|t| !t.trim().is_empty());
            if title.is_some() || notes.is_some() {
                let lib = self.eng.library.clone();
                let done =
                    self.eng.rt.block_on(lib.update_game(id, GamePatch { title, notes, ..GamePatch::default() }));
                if let Err(e) = done {
                    tracing::warn!(error = %e, "last edits were not saved");
                }
            }
        }
    }

    pub fn game_body(&mut self, ui: &mut Ui, s: &mut GameSheet, me: Me) -> bool {
        let t = self.t;
        let Some(g) = self.games.get(&s.id).cloned() else { return true };
        let w = ui.available_width();
        ui.spacing_mut().item_spacing.y = 0.0;
        let (r, _) = ui.allocate_exact_size(vec2(w, HERO), Sense::hover());
        let (full, wash) =
            (self.pics.get(g.cover_key.as_deref(), Cut::Full), self.pics.get(g.cover_key.as_deref(), Cut::Wash));
        banner(ui, &t, r, full, wash, me, &g.title);
        self.game_title(ui, r, s, &g);

        let pad = 28.0;
        let right = 304.0;
        let left_w = w - pad * 2.0 - right - 28.0;
        let top = r.bottom() + 20.0;
        let mut ends = [top; 2];
        let l = UiBuilder::new().id_salt("left").max_rect(rr(r.left() + pad, top, left_w, 4000.0));
        ends[0] = ui.scope_builder(l, |ui| self.game_left(ui, s, &g)).response.rect.bottom();
        let rx = r.right() - pad - right;
        let q = UiBuilder::new().id_salt("right").max_rect(rr(rx, top, right, 4000.0));
        ends[1] = ui.scope_builder(q, |ui| self.game_right(ui, &g)).response.rect.bottom();
        let end = ends[0].max(ends[1]) + 18.0;
        ui.allocate_rect(Rect::from_min_max(r.left_bottom(), pos2(r.right(), end)), Sense::hover());

        // Notes save themselves a moment after typing stops.
        if let Some(at) = s.typed {
            if self.now - at > 0.6 {
                s.typed = None;
                self.save_words(s.id, None, Some(s.notes.clone()));
            } else {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(620));
            }
        }
        false
    }

    fn game_title(&mut self, ui: &mut Ui, r: Rect, s: &mut GameSheet, g: &GameView) {
        let t = self.t;
        let p = ui.painter_at(r);
        let x = r.left() + 28.0;
        let w = (r.width() * 0.52).min(560.0);
        let mut line = g.genres.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
        if g.release_date.is_some() {
            let d = format!("Released {}", words::date(g.release_date.as_deref()));
            line = if line.is_empty() { d } else { format!("{line}. {d}.") };
        }
        block(&p, pos2(x, r.bottom() - 42.0), w + 100.0, 1, &line, St(14.0, REG, white(0.82)));
        let base = r.bottom() - 54.0;
        if s.editing {
            let b = rr(x - 10.0, base - 50.0, w + 20.0, 50.0);
            fill(&p, b, 8.0, fade(NIGHT, 0.75));
            stroke(&p, b, 8.0, 1.6, t.accent_hi);
            let e = TextEdit::singleline(&mut s.title)
                .frame(egui::Frame::NONE)
                .font(font(26.0, HEAVY))
                .text_color(Color32::WHITE)
                .align(egui::Align2::LEFT_CENTER)
                .desired_width(w);
            let x = ui.put(b.shrink2(vec2(10.0, 2.0)), e);
            if !x.has_focus() && !x.lost_focus() {
                x.request_focus();
            }
            if x.lost_focus() {
                s.editing = false;
                if !ui.input(|i| i.key_pressed(Key::Escape)) {
                    self.save_words(s.id, Some(s.title.clone()), None);
                }
            }
            return;
        }
        let (gal, size) = title_fit(&p, &g.title, HEAVY, Color32::WHITE, w, 44.0, 24.0);
        let at = pos2(x, base - gal.size().y - 2.0);
        let b = Rect::from_min_size(at, gal.size()).expand2(vec2(10.0, 4.0));
        let last = gal.rows.last().map_or(0.0, |r| r.pos.x + r.size.x);
        galley_paint(&p, &gal, at, &|_| Color32::WHITE);
        let hx = hit(ui, b, "title", "Rename").on_hover_text("Rename");
        let h = warm(ui, &hx);
        icon(&p, "pencil", pos2(at.x + last + 20.0, at.y + gal.size().y - size * 0.5), 17.0, white(0.35 + 0.65 * h));
        if hx.clicked() {
            s.title = g.title.clone();
            s.editing = true;
        }
    }

    fn game_left(&mut self, ui: &mut Ui, s: &mut GameSheet, g: &GameView) {
        let t = self.t;
        ui.spacing_mut().item_spacing = vec2(10.0, 14.0);
        ui.horizontal(|ui| {
            if g.installed {
                let run = g.running_since.is_some();
                let b = btn(if run { "Running" } else { "Play" }).icon("play").kind(Bk::Primary).h(44.0).enabled(!run);
                if b.show(ui, &t).clicked() {
                    self.play(g.id);
                }
            }
            let k = if g.is_goat { Bk::Gold } else { Bk::Plain };
            if btn("G.O.A.T.").icon("crown").kind(k).h(44.0).show(ui, &t).clicked() {
                self.set_goat((!g.is_goat).then_some(g.id));
            }
            if btn("Change cover").icon("image").h(44.0).show(ui, &t).clicked() {
                self.open_match(g.id);
            }
        });
        ui.horizontal(|ui| {
            let items = words::STATUSES.map(|x| (words::status(x), t.status(x)));
            if let Some(i) = segments(ui, &t, "status", &items, Some(Self::status_index(g.status))) {
                self.patch(g.id, GamePatch { status: Some(words::STATUSES[i]), ..GamePatch::default() });
            }
            ui.add_space(6.0);
            self.rate(ui, g);
        });
        label(ui, &t, "Notes");
        ui.add_space(-6.0);
        if area(ui, &t, "notes", &mut s.notes, "Notes, thoughts, where you left off...", 92.0).changed() {
            s.typed = Some(self.now);
        }
        self.session_list(ui, s);
    }

    // One to five stars; choosing the current value clears it.
    fn rate(&mut self, ui: &mut Ui, g: &GameView) {
        let t = self.t;
        let (r, _) = ui.allocate_exact_size(vec2(5.0 * 27.0, 36.0), Sense::hover());
        let cells: Vec<Rect> = (0..5).map(|i| rr(r.left() + i as f32 * 27.0, r.top(), 27.0, 36.0)).collect();
        let hits: Vec<_> =
            cells.iter().enumerate().map(|(i, c)| hit(ui, *c, ("star", i), &words::count(i + 1, "star"))).collect();
        let over = hits.iter().position(|h| h.hovered());
        let now = g.rating.unwrap_or(0);
        for (i, h) in hits.iter().enumerate() {
            let lit = over.map_or(i < usize::from(now), |o| i <= o);
            let pop = switch(ui.ctx(), h.id.with("pop"), over == Some(i), 0.14);
            let c = if lit { t.star } else { fade(t.ink3, 0.5) };
            icon(ui.painter(), "star", cells[i].center(), 20.0 + 4.0 * pop.round(), c);
            ring(ui.painter(), h, cells[i].shrink(3.0), 5.0, &t);
            if h.clicked() {
                let v = i as i64 + 1;
                let rating = if i64::from(now) == v { None } else { Rating::new(v).ok() };
                self.patch(g.id, GamePatch { rating: Some(rating), ..GamePatch::default() });
            }
        }
    }

    fn session_list(&mut self, ui: &mut Ui, s: &mut GameSheet) {
        let t = self.t;
        let w = ui.available_width();
        let (r, _) = ui.allocate_exact_size(vec2(w, 26.0), Sense::hover());
        text(ui.painter(), r.left_center(), Align2::LEFT_CENTER, "Recent sessions", St(14.5, BOLD, t.ink));
        ui.spacing_mut().item_spacing.y = 2.0;
        let list = match &s.sessions {
            None => return,
            Some(Err(e)) => return para(ui, e, St(13.5, REG, t.bad)),
            Some(Ok(v)) if v.is_empty() => return note(ui, &t, "No sessions yet."),
            Some(Ok(v)) => v,
        };
        if list.len() > 3 {
            let name = if s.all { "Show fewer".to_string() } else { format!("Show all {}", list.len().min(50)) };
            let b = btn(&name).kind(Bk::Ghost).small();
            let bw = b.width(ui.painter());
            if b.at(ui, &t, pos2(r.right() - bw, r.top() - 3.0), "all").clicked() {
                s.all = !s.all;
            }
        }
        // Bars compare each session with the longest one shown.
        let shown = &list[..list.len().min(if s.all { 50 } else { 3 })];
        let most = shown.iter().map(|x| x.minutes).fold(1.0, f64::max);
        for x in shown {
            let (r, _) = ui.allocate_exact_size(vec2(w, 34.0), Sense::hover());
            let p = ui.painter();
            let cy = r.center().y;
            text(p, pos2(r.left(), cy), Align2::LEFT_CENTER, &words::date_time(x.started_at), St(13.5, REG, t.ink));
            let bar = rr(r.left() + 160.0, cy - 2.0, (w - 370.0).max(40.0), 4.0);
            fill(p, bar, 2.0, t.surface3);
            let k = (x.minutes / most) as f32;
            fill(p, rr(bar.left(), bar.top(), (bar.width() * k).max(4.0), 4.0), 2.0, t.accent);
            let long = if x.ended_at.is_some() { words::minutes(x.minutes) } else { "in progress".into() };
            text(p, pos2(bar.right() + 16.0, cy), Align2::LEFT_CENTER, &long, St(13.5, MED, t.ink));
            text(p, pos2(r.right(), cy), Align2::RIGHT_CENTER, words::source(x.source), St(12.5, REG, t.ink3));
        }
    }

    fn game_right(&mut self, ui: &mut Ui, g: &GameView) {
        let t = self.t;
        let w = ui.available_width();
        ui.spacing_mut().item_spacing = vec2(8.0, 10.0);
        let last = if g.running_since.is_some() { "Now".into() } else { words::date(g.last_played.as_deref()) };
        let (r, _) = ui.allocate_exact_size(vec2(w, if g.has_estimate { 186.0 } else { 164.0 }), Sense::hover());
        let p = ui.painter();
        fill(p, r, t.round(), t.surface2);
        text(p, r.min + vec2(18.0, 15.0), Align2::LEFT_TOP, &g.playtime, St(32.0, HEAVY, t.ink));
        text(p, r.min + vec2(18.0, 55.0), Align2::LEFT_TOP, "total playtime", St(13.0, REG, t.ink2));
        let facts =
            [("Sessions", g.play_count.to_string()), ("Last played", last), ("Added", words::date(Some(&g.added_at)))];
        let mut y = r.top() + 88.0;
        for (a, b) in facts {
            text(p, pos2(r.left() + 18.0, y), Align2::LEFT_TOP, a, St(13.0, REG, t.ink2));
            text(p, pos2(r.right() - 18.0, y), Align2::RIGHT_TOP, &b, St(13.0, SEMI, t.ink));
            y += 23.0;
        }
        if g.has_estimate {
            text(p, pos2(r.left() + 18.0, y), Align2::LEFT_TOP, "Includes an estimate from v1", St(12.5, REG, t.warn));
        }
        ui.add_space(4.0);
        heading(ui, &t, "Install and detection");
        let Some(i) = &g.install else {
            note(
                ui,
                &t,
                "Not installed. Link an executable and MooDeX will launch the game and record exact playtime.",
            );
            if btn("Link executable").icon("link").kind(Bk::Primary).show(ui, &t).clicked() {
                self.link_exe(g.id);
            }
            if btn("Steam, Epic or shortcut").show(ui, &t).clicked() {
                self.open_launch(g);
            }
            return;
        };
        para(ui, &words::launch(&i.launch), St(12.5, REG, t.ink2));
        if let Some(d) = &i.detect_exe {
            para(ui, &format!("Detects: {d}"), St(12.5, REG, t.ink2));
        }
        if g.install_missing {
            para(
                ui,
                "Its files are gone from this PC. Your playtime is kept, and it is linked again if you reinstall it.",
                St(13.0, MED, t.bad),
            );
        }
        ui.horizontal(|ui| {
            if btn("Link again").icon("link").small().show(ui, &t).clicked() {
                self.link_exe(g.id);
            }
            if btn("Detection exe").small().show(ui, &t).clicked() {
                self.pick_detect(g.id, i.clone());
            }
        });
        ui.horizontal(|ui| {
            if btn("Advanced").kind(Bk::Ghost).small().show(ui, &t).clicked() {
                self.open_launch(g);
            }
            if btn("Unlink").kind(Bk::Danger).small().show(ui, &t).clicked() {
                self.set_install(g.id, None, "Unlinked");
            }
        });
    }

    pub fn game_foot(&mut self, ui: &mut Ui, s: &mut GameSheet) -> bool {
        let t = self.t;
        let done = btn("Done").show(ui, &t).clicked();
        let Some(g) = self.games.get(&s.id).cloned() else { return true };
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            if btn("Delete").icon("trash").kind(Bk::Danger).show(ui, &t).clicked() {
                let n = words::count(g.play_count as usize, "play session");
                let what = format!("Remove \"{}\" and its {n} from your library? This cannot be undone.", g.title);
                self.ask("Delete game?", what, "Delete", true, move |a| {
                    let (e, id, name) = (a.eng.clone(), g.id, g.title.clone());
                    a.eng.run(async move { e.delete_game(id).await }, move |a, _, r| {
                        a.report(r, &format!("Deleted {name}"));
                    });
                });
            }
        });
        done
    }

    // ---------- how a game is launched ----------

    fn set_install(&mut self, id: GameId, i: Option<Install>, ok: &'static str) {
        let lib = self.eng.library.clone();
        self.eng.run(async move { lib.set_install(id, i).await }, move |a, _, r| {
            a.report(r.map_err(Into::into), ok);
        });
    }

    fn link_exe(&mut self, id: GameId) {
        self.eng.run(pick("Choose the game's executable", "Programs", &["exe"]), move |a, _, p| {
            if let Some(path) = p {
                let launch = LaunchTarget::Exe { path, args: vec![], working_dir: None };
                a.set_install(id, Some(Install { launch, detect_exe: None }), "Executable linked");
            }
        });
    }

    fn pick_detect(&mut self, id: GameId, now: Install) {
        let title = "Choose the exe that runs while you play (the real game, not the launcher)";
        self.eng.run(pick(title, "Programs", &["exe"]), move |a, _, p| {
            if p.is_some() {
                a.set_install(id, Some(Install { detect_exe: p, ..now }), "Detection executable set");
            }
        });
    }

    fn open_launch(&mut self, g: &GameView) {
        let mut s = LaunchSheet {
            id: g.id,
            how: 1,
            target: String::new(),
            args: String::new(),
            detect: String::new(),
            err: String::new(),
        };
        if let Some(i) = &g.install {
            (s.how, s.target) = match &i.launch {
                LaunchTarget::Exe { path, args, .. } => {
                    let quote =
                        |a: &String| if a.contains(' ') || a.is_empty() { format!("\"{a}\"") } else { a.clone() };
                    s.args = args.iter().map(quote).collect::<Vec<_>>().join(" ");
                    (0, path.to_string())
                }
                LaunchTarget::Uri { uri } => (1, uri.clone()),
                LaunchTarget::Shortcut { path } => (2, path.to_string()),
            };
            s.detect = i.detect_exe.as_ref().map(ToString::to_string).unwrap_or_default();
        }
        self.open(Kind::Launch(Box::new(s)));
    }

    pub fn launch_body(&mut self, ui: &mut Ui, s: &mut LaunchSheet, me: Me) -> bool {
        let t = self.t;
        let w = ui.available_width();
        label(ui, &t, "Launch with");
        let kinds = ["Executable", "Store address (steam://, com.epicgames.launcher://)", "Shortcut (.lnk or .url)"];
        if let Some(i) = select(ui, &t, "how", &kinds, s.how, w) {
            s.how = i;
        }
        let browse = |ui: &mut Ui, value: &mut String, hint: &str, id: &str| {
            ui.horizontal(|ui| {
                let b = btn("Browse");
                let bw = b.width(ui.painter());
                field(ui, &t, id, value, hint, w - bw - 10.0, "");
                b.show(ui, &t).clicked()
            })
            .inner
        };
        label(ui, &t, "Target");
        let hint = ["C:\\Games\\Game\\game.exe", "steam://rungameid/1091500", "C:\\Games\\Game.lnk"][s.how];
        if browse(ui, &mut s.target, hint, "target") {
            let (uid, ext): (u64, &[&str]) = (me.uid, if s.how == 2 { &["lnk", "url"] } else { &["exe"] });
            let (title, name) =
                if s.how == 2 { ("Choose a shortcut", "Shortcuts") } else { ("Choose an executable", "Programs") };
            let ext: Vec<String> = ext.iter().map(ToString::to_string).collect();
            let work = async move {
                let ext: Vec<&str> = ext.iter().map(String::as_str).collect();
                pick(title, name, &ext).await
            };
            self.eng.run(work, move |a, _, p| {
                if let (Some(Kind::Launch(s)), Some(p)) = (a.kind_of(uid), p) {
                    s.target = p.into_string();
                }
            });
        }
        if s.how == 0 {
            label(ui, &t, "Arguments");
            field(ui, &t, "args", &mut s.args, "-fullscreen", w, "");
        }
        label(ui, &t, "Detection executable");
        if browse(ui, &mut s.detect, "C:\\Games\\Game\\game.exe", "detect") {
            let uid = me.uid;
            self.eng.run(pick("Choose the real game executable", "Programs", &["exe"]), move |a, _, p| {
                if let (Some(Kind::Launch(s)), Some(p)) = (a.kind_of(uid), p) {
                    s.detect = p.into_string();
                }
            });
        }
        note(
            ui,
            &t,
            "For Steam, Epic or Ubisoft games, launch with the store address and set the detection exe to the game's real \
             executable. MooDeX matches the full path only, never a partial name.",
        );
        if !s.err.is_empty() {
            para(ui, &s.err, St(13.5, MED, t.bad));
        }
        false
    }

    pub fn launch_foot(&mut self, ui: &mut Ui, s: &mut LaunchSheet, me: Me) -> bool {
        let t = self.t;
        if btn("Save").kind(Bk::Primary).show(ui, &t).clicked() {
            let target = s.target.trim().to_string();
            let launch = match s.how {
                0 => LaunchTarget::Exe { path: target.into(), args: words::split_args(&s.args), working_dir: None },
                1 => LaunchTarget::Uri { uri: target },
                _ => LaunchTarget::Shortcut { path: target.into() },
            };
            let d = s.detect.trim();
            let i = Install { launch, detect_exe: (!d.is_empty()).then(|| d.into()) };
            let (lib, id, uid) = (self.eng.library.clone(), s.id, me.uid);
            self.eng.run(async move { lib.set_install(id, Some(i)).await }, move |a, _, r| match r {
                Ok(()) => {
                    a.close(uid);
                    a.toast("Launch settings saved", Tone::Good);
                }
                Err(e) => {
                    if let Some(Kind::Launch(s)) = a.kind_of(uid) {
                        s.err = e.to_string();
                    }
                }
            });
        }
        btn("Cancel").kind(Bk::Ghost).show(ui, &t).clicked()
    }

    // ---------- a game found on RAWG ----------

    pub fn load_detail(&mut self, uid: u64, id: i64) {
        let rawg = self.eng.rawg.clone();
        self.eng.run(async move { rawg.details(id).await }, move |a, _, r| {
            if let Some(Kind::Detail(d)) = a.kind_of(uid) {
                d.info = Some(r.map_err(|e| crate::error::ApiError::from(e).message));
            }
        });
    }

    pub fn detail_body(&mut self, ui: &mut Ui, d: &mut DetailSheet, me: Me) -> bool {
        let t = self.t;
        let w = ui.available_width();
        ui.spacing_mut().item_spacing.y = 0.0;
        let (r, _) = ui.allocate_exact_size(vec2(w, HERO), Sense::hover());
        let key = d.find.cover.clone();
        let (full, wash) = (self.pics.get(key.as_deref(), Cut::Full), self.pics.get(key.as_deref(), Cut::Wash));
        banner(ui, &t, r, full, wash, me, &d.find.game.name);
        let p = ui.painter_at(r);
        block(
            &p,
            pos2(r.left() + 28.0, r.bottom() - 42.0),
            w * 0.7,
            1,
            &crate::discover::about(&d.find),
            St(14.0, REG, white(0.82)),
        );
        let (gal, _) = title_fit(&p, &d.find.game.name, HEAVY, Color32::WHITE, w * 0.54, 42.0, 24.0);
        galley_paint(&p, &gal, pos2(r.left() + 28.0, r.bottom() - 56.0 - gal.size().y), &|_| Color32::WHITE);
        egui::Frame::NONE.inner_margin(egui::Margin::symmetric(28, 18)).show(ui, |ui| {
            ui.set_width(w - 56.0);
            ui.spacing_mut().item_spacing.y = 8.0;
            match &d.info {
                None => note(ui, &t, "Loading details..."),
                Some(Err(e)) => para(ui, e, St(14.0, REG, t.bad)),
                Some(Ok(i)) => detail_words(ui, &t, i),
            }
        });
        false
    }

    pub fn detail_foot(&mut self, ui: &mut Ui, d: &mut DetailSheet) -> bool {
        let t = self.t;
        if let Some(id) = self.owned(d.find.game.id) {
            let x = btn("Open in library").kind(Bk::Primary).show(ui, &t).clicked();
            if x {
                self.open_game(id, None);
            }
            return x;
        }
        let busy = self.adding(d.find.game.id);
        if btn("Add to library").icon("plus").kind(Bk::Primary).enabled(!busy).show(ui, &t).clicked() {
            self.add_find(&d.find, words::STATUSES.get(d.status).copied().unwrap_or(Status::Backlog));
        }
        let names = words::STATUSES.map(words::status);
        if let Some(i) = select(ui, &t, "status", &names, d.status, 170.0) {
            d.status = i;
        }
        false
    }
}

fn detail_words(ui: &mut Ui, t: &T, i: &RawgGameDetail) {
    let list = |v: &[String]| if v.is_empty() { "Unknown".to_string() } else { v.join(", ") };
    let released = i.released.as_ref().map_or("To be announced".into(), |d| words::date(Some(d)));
    let facts = [
        ("Released", released),
        ("Developer", list(&i.developers)),
        ("Genres", list(&i.genres)),
        ("Platforms", list(&i.platforms)),
        ("Metacritic", i.metacritic.map_or("No score".into(), |m| m.to_string())),
    ];
    let w = ui.available_width();
    for (name, value) in facts {
        let g = lay(ui.painter(), &value, St(14.0, MED, t.ink), w - 120.0, 0, Some(21.0));
        let (r, _) = ui.allocate_exact_size(vec2(w, g.size().y), Sense::hover());
        text(ui.painter(), r.min + vec2(0.0, 2.0), Align2::LEFT_TOP, name, St(13.5, REG, t.ink2));
        ui.painter().galley(Pos2::new(r.left() + 120.0, r.top()), g, t.ink);
    }
    ui.add_space(8.0);
    let about: String = i.description.chars().take(1600).collect();
    para(ui, if about.trim().is_empty() { "No description." } else { &about }, St(14.5, REG, t.ink2));
}
