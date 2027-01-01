// add_sheet.rs - Adding games: the chosen cover stands on a lit stage at the left, ways to find it are at the right.

use crate::app::App;
use crate::engine::{pick, Find};
use crate::gfx::*;
use crate::kit::Kind as Bk;
use crate::kit::*;
use crate::pics::Cut;
use crate::sheets::{Kind, Lookup, Me};
use crate::theme::{black, fade, glow, mix, white};
use crate::words;
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Key, Pos2, Rect, ScrollArea, Sense, Ui, UiBuilder};
use moodex_core::{GameDraft, GameId};
use std::rc::Rc;

const NIGHT: Color32 = Color32::from_rgb(8, 10, 17);
const STAGE: f32 = 330.0;
const FOOT: f32 = 74.0;

#[derive(Default)]
pub struct AddSheet {
    tab: usize,
    pub look: Lookup,
    status: usize,
    title: String,
    err: String,
}

pub struct PcSheet {
    pub path: String,
    pub title: String,
    // The title was changed by hand after the last search or choice.
    typed: bool,
    pub look: Lookup,
    pub busy: bool,
}

impl AddSheet {
    pub fn new() -> Self {
        Self { status: 2, ..Self::default() }
    }

    // Starting from a program on this PC.
    pub fn from_pc() -> Self {
        Self { tab: 1, ..Self::new() }
    }

    #[cfg(feature = "tour")]
    pub fn show(tab: usize, title: &str) -> Self {
        Self { tab, title: title.into(), ..Self::new() }
    }
}

impl PcSheet {
    pub fn new(path: String) -> Self {
        Self { path, title: String::new(), typed: false, look: Lookup::default(), busy: false }
    }

    // The file and the folder it is in.
    fn place(&self) -> (&str, &str) {
        self.path.rsplit_once(['\\', '/']).map_or((self.path.as_str(), ""), |(dir, file)| (file, dir))
    }

    // The chosen match, unless a title of the user's own asks for a separate game.
    fn stands_for(&self, name: &str) -> bool {
        !self.typed || self.title.trim() == name
    }
}

// The two halves of the pop-up: the stage, and the padded space beside it.
fn halves(ui: &mut Ui) -> (Rect, Rect) {
    let h = (ui.ctx().content_rect().height() - 70.0).min(580.0);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
    let left = Rect::from_min_max(r.min, pos2(r.left() + STAGE, r.bottom()));
    (left, Rect::from_min_max(pos2(left.right() + 28.0, r.top() + 22.0), pos2(r.right() - 28.0, r.bottom())))
}

impl App {
    // The game being added, as a poster that turns with the pointer.
    fn add_stage(&mut self, ui: &Ui, r: Rect, cover: Option<&str>, title: &str, sub: &str) {
        let ctx = ui.ctx().clone();
        let t = self.t;
        let p = ui.painter_at(r);
        let round = (t.round() + 4.0) as u8;
        let side = CornerRadius { nw: round, sw: round, ne: 0, se: 0 };
        p.rect_filled(r, side, NIGHT);
        let mut tone = t.accent_hi;
        if let Some(s) = self.pics.get(cover, Cut::Wash) {
            let shape = egui::epaint::RectShape::filled(r, side, white(0.42 * s.k));
            p.add(shape.with_texture(s.id, cover_uv(s.size, r)));
            tone = s.tone;
        }
        let ph = (r.height() * 0.56).min(312.0);
        let size = vec2(ph * 0.75, ph);
        let c = pos2(r.center().x, r.top() + 40.0 + ph / 2.0);
        let floor = c.y + ph / 2.0 + 14.0;
        light(&p, Rect::from_center_size(c, vec2(size.x * 2.0, ph * 1.5)), glow(tone, 0.34));
        light(&p, Rect::from_center_size(pos2(c.x, floor), vec2(size.x * 1.9, 60.0)), glow(tone, 0.4));
        // Darker toward the words; the last strip follows the rounded corner.
        let y = r.bottom() - f32::from(round);
        let low = Rect::from_min_max(pos2(r.left(), floor - 40.0), pos2(r.right(), y));
        grad(&p, low, true, &[(0.0, fade(NIGHT, 0.0)), (0.7, fade(NIGHT, 0.7))]);
        let strip = Rect::from_min_max(pos2(r.left(), y), r.max);
        p.with_clip_rect(strip.intersect(p.clip_rect())).rect_filled(r, side, fade(NIGHT, 0.7));

        let clock = self.drift_clock(&ctx);
        let id = ui.scope_id().with("add-stage");
        let q = ctx.pointer_hover_pos().filter(|q| r.contains(*q));
        let (gy, gx) = q.map_or((0.0, 0.0), |q| {
            (((q.x - c.x) / size.x).clamp(-1.0, 1.0) * 0.36, -((q.y - c.y) / size.y).clamp(-1.0, 1.0) * 0.24)
        });
        // Each new choice swings in from the side.
        let key = egui::Id::unique((title, cover));
        let last: Option<(egui::Id, f64)> = ctx.data_mut(|d| d.get_temp(id));
        let at = match last {
            Some((k, at)) if k == key => at,
            _ => {
                ctx.data_mut(|d| d.insert_temp(id, (key, self.now)));
                self.now
            }
        };
        let k = ease(since(&ctx, at, 0.0, 0.45));
        let ry = glide(&ctx, id.with("y"), gy, 8.0) + (clock * 0.6).sin() * 0.11 + (1.0 - k) * 0.8;
        let rx = glide(&ctx, id.with("x"), gx, 8.0) + (clock * 0.47).cos() * 0.03;
        let bob = (clock * 0.9).sin() * 3.0;
        let pose = Pose { c: c + vec2(0.0, bob), size, rx, ry, lift: 0.0, dist: 900.0 };
        shadow(&p, rr(c.x - size.x * 0.4, floor - 6.0, size.x * 0.8, 8.0), 3.0, 16.0, black(0.7));
        let slab = plate(&ctx, 0.75);
        for i in 0..7 {
            let z = i as f32 / 6.0;
            face(&p, slab, UV, &pose, -14.0 * (1.0 - z), |_, _| mix(dim(tone, 0.12), dim(tone, 0.4), z));
        }
        let shot = self.pics.get(cover, Cut::Poster);
        if shot.is_none_or(|s| s.k < 1.0) {
            let (a, b) = (dim(tone, 0.34), dim(tone, 0.12));
            face(&p, slab, UV, &pose, 0.3, |_, v| mix(a, b, v));
            if title.is_empty() {
                icon(&p, "gamepad", pose.c, 74.0, white(0.35));
            } else {
                center_text(
                    &p,
                    Rect::from_center_size(pose.c, size),
                    &words::initials(title),
                    St(62.0, HEAVY, white(0.5)),
                );
            }
        }
        if let Some(s) = shot {
            face(&p, s.id, UV, &pose, 0.5, |_, _| white(s.k));
        }
        sheen(&p, &pose, 0.75, Lean { hover: 1.0, rx, ry }, 0.2);

        let name = if title.is_empty() { "Your next game" } else { title };
        let (gal, _) = title_fit(&p, name, HEAVY, Color32::WHITE, r.width() - 48.0, 25.0, 17.0);
        // Two lines at most, each centred under the poster.
        let ty = floor + 20.0;
        galley_centred(&p, &gal, r.center().x, ty, white(k));
        centered(&p, r.center().x, ty + gal.size().y + 8.0, r.width() - 48.0, sub, St(13.5, REG, white(0.78 * k)));
    }

    fn add_head(&self, ui: &Ui, at: Pos2, title: &str, sub: &str) {
        text(ui.painter(), at, Align2::LEFT_TOP, title, St(23.0, WIDE, self.t.ink));
        text(ui.painter(), at + vec2(0.0, 34.0), Align2::LEFT_TOP, sub, St(13.5, REG, self.t.ink2));
    }

    // Where the finished game goes, and the button that puts it there. True when it is pressed.
    fn add_foot(&self, ui: &mut Ui, r: Rect, status: Option<&mut usize>, b: Btn<'_>) -> bool {
        let t = self.t;
        let y = r.bottom() - FOOT;
        hairline(ui.painter(), r.left() - 28.0, r.right() + 28.0, y, t.line);
        if let Some(now) = status {
            let mut own = ui.new_child(UiBuilder::new().max_rect(rr(r.left(), y + 19.0, r.width(), 36.0)));
            let items = words::STATUSES.map(|s| (words::status(s), t.status(s)));
            if let Some(i) = segments(&mut own, &t, "status", &items, Some(*now)) {
                *now = i;
            }
        }
        let bw = b.width(ui.painter());
        b.at(ui, &t, pos2(r.right() - bw, y + 16.0), "go").clicked()
    }

    pub fn add_body(&mut self, ui: &mut Ui, a: &mut AddSheet, me: Me) -> bool {
        let t = self.t;
        let (left, r) = halves(ui);
        let title = if a.tab == 1 { "Add a PC game" } else { "Add a game" };
        self.add_head(ui, r.min, title, "Find it online, pick it from this PC, or type it in.");
        let mut own = ui.new_child(UiBuilder::new().max_rect(rr(r.left(), r.top() + 66.0, r.width(), 36.0)));
        let items = [("Search", t.ink), ("From this PC", t.ink), ("By hand", t.ink)];
        if let Some(i) = segments(&mut own, &t, "how", &items, Some(a.tab)) {
            a.tab = i;
        }
        let body = Rect::from_min_max(pos2(r.left(), r.top() + 116.0), pos2(r.right(), r.bottom() - FOOT));
        match a.tab {
            0 => self.add_search(ui, left, r, body, a, me),
            1 => self.add_file(ui, left, body, me),
            _ => self.add_typed(ui, left, r, body, a, me),
        }
    }

    fn add_search(&mut self, ui: &mut Ui, left: Rect, r: Rect, body: Rect, a: &mut AddSheet, me: Me) -> bool {
        let t = self.t;
        let (up, down, enter) = ui.input_mut(|i| {
            let none = egui::Modifiers::NONE;
            (i.consume_key(none, Key::ArrowUp), i.consume_key(none, Key::ArrowDown), i.key_pressed(Key::Enter))
        });
        let bar = rr(body.left(), body.top(), body.width(), 42.0);
        let x = field_at(ui, &t, bar, "q", &mut a.look.q, "Game title", "search", false);
        // Asked before the box takes the keyboard back, which would hide the answer.
        let enter = enter && x.lost_focus();
        if me.fresh || enter {
            x.request_focus();
        }
        let q = a.look.q.trim().to_string();
        if x.changed() {
            if q.is_empty() {
                a.look.clear();
            } else {
                let (uid, q) = (me.uid, q.clone());
                self.later(move |a| a.look_search(uid, q));
            }
        }
        // Before anything is typed, what is popular now makes a good start.
        let (list, head) = if q.is_empty() {
            let v: Vec<Find> = self.disc.trending().iter().take(12).cloned().collect();
            let head = if v.is_empty() { "Type a title to search 800,000 games." } else { "Trending right now" };
            (v, head.to_string())
        } else if a.look.note.is_empty() {
            (a.look.list.clone(), words::count(a.look.list.len(), "result"))
        } else {
            (a.look.list.clone(), a.look.note.clone())
        };
        let last = list.len().saturating_sub(1);
        let mut at = a.look.chosen.unwrap_or(0).min(last);
        at = (at + usize::from(down)).saturating_sub(usize::from(up)).min(last);
        text(ui.painter(), pos2(body.left(), body.top() + 56.0), Align2::LEFT_TOP, &head, St(13.0, SEMI, t.ink2));
        let rows =
            Rect::from_min_max(pos2(body.left() - 8.0, body.top() + 80.0), pos2(body.right() + 12.0, body.bottom()));
        let mut twice = false;
        let mut own = ui.new_child(UiBuilder::new().max_rect(rows));
        own.set_clip_rect(rows.intersect(ui.clip_rect()));
        ScrollArea::vertical().id_salt("found").auto_shrink(false).show(&mut own, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for (i, f) in list.iter().enumerate() {
                let (x, row) = self.find_row(ui, f, i == at, 100.0);
                if self.owned(f.game.id).is_some() {
                    self.tag(ui, row, "In library");
                }
                if (up || down) && i == at {
                    x.scroll_to_me(None);
                }
                if x.clicked() {
                    at = i;
                }
                twice |= x.double_clicked();
            }
            ui.add_space(8.0);
        });
        a.look.chosen = Some(at);
        let Some(f) = list.get(at) else {
            self.add_stage(ui, left, None, "", "Search for it and see it here first.");
            self.add_foot(ui, r, Some(&mut a.status), btn("Add to library").kind(Bk::Primary).h(42.0).enabled(false));
            return false;
        };
        self.add_stage(ui, left, f.cover.as_deref(), &f.game.name, &crate::discover::about(f));
        let owned = self.owned(f.game.id);
        let b = match owned {
            Some(_) => btn("Open it").icon("up-right").h(42.0),
            None => btn("Add to library").icon("plus").kind(Bk::Primary).h(42.0).enabled(!self.adding(f.game.id)),
        };
        let go = self.add_foot(ui, r, Some(&mut a.status), b);
        if go || twice || (enter && !q.is_empty()) {
            match owned {
                Some(id) => {
                    self.open_game(id, None);
                    return true;
                }
                None => self.add_find(f, words::STATUSES[a.status]),
            }
        }
        false
    }

    // A place to drop a program, or click to look for it.
    fn add_file(&mut self, ui: &mut Ui, left: Rect, body: Rect, me: Me) -> bool {
        let t = self.t;
        self.add_stage(ui, left, None, "", "Link its program and MooDeX records every hour you play.");
        let r = Rect::from_min_max(body.min, pos2(body.right(), body.bottom() + FOOT - 28.0));
        let x = hit(ui, r, "drop", "Choose the game's program");
        let over = ui.input(|i| !i.raw.hovered_files.is_empty());
        let h = warm(ui, &x).max(switch(ui.ctx(), x.id.with("over"), over, 0.15));
        let p = ui.painter().clone();
        fill(&p, r, t.round() + 2.0, mix(t.surface2, t.accent, 0.12 * h));
        let edge = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
        p.extend(egui::Shape::dashed_line(&edge, egui::Stroke::new(1.5, mix(t.ink3, t.accent_hi, h)), 7.0, 6.0));
        ring(&p, &x, r, t.round(), &t);
        let c = r.center() - vec2(0.0, 26.0 + 5.0 * h);
        p.circle_filled(c - vec2(0.0, 26.0), 34.0, mix(t.surface3, t.accent, 0.3 + 0.7 * h));
        icon(&p, "download", c - vec2(0.0, 26.0), 28.0, mix(t.ink, Color32::WHITE, h));
        let words = if over { "Let go to add it" } else { "Drop the game's .exe here" };
        centered(&p, c.x, r.center().y + 8.0, r.width() - 60.0, words, St(18.0, WIDE, t.ink));
        centered(&p, c.x, r.center().y + 40.0, r.width() - 60.0, "or click to browse this PC", St(14.0, REG, t.ink2));
        let dropped = ui.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_owned()));
        if let Some(d) = dropped {
            if d.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) {
                self.open(Kind::AddPc(PcSheet::new(d.to_string_lossy().into_owned())));
                return true;
            }
            self.toast_bad("That is not a program. Drop the game's .exe file.");
        }
        if x.clicked() {
            self.choose_program(me.uid);
        }
        false
    }

    fn add_typed(&mut self, ui: &mut Ui, left: Rect, r: Rect, body: Rect, a: &mut AddSheet, me: Me) -> bool {
        let t = self.t;
        let title = a.title.trim().to_string();
        self.add_stage(ui, left, None, &title, "You can give it a cover afterwards.");
        text(ui.painter(), body.min + vec2(0.0, 2.0), Align2::LEFT_TOP, "Title", St(13.0, SEMI, t.ink2));
        let bar = rr(body.left(), body.top() + 24.0, body.width(), 42.0);
        let x = field_at(ui, &t, bar, "title", &mut a.title, "What is it called?", "pencil", false);
        if x.changed() {
            a.err.clear();
        }
        let say = if a.err.is_empty() {
            ("For games that are not online anywhere, or your own projects.", t.ink2)
        } else {
            (a.err.as_str(), t.bad)
        };
        block(ui.painter(), body.min + vec2(0.0, 80.0), body.width(), 2, say.0, St(13.5, REG, say.1));
        let enter = x.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        let b = btn("Add to library").icon("plus").kind(Bk::Primary).h(42.0);
        if self.add_foot(ui, r, Some(&mut a.status), b) || enter {
            if title.is_empty() {
                a.err = "Enter a title first.".into();
                return false;
            }
            let draft = GameDraft { title: title.clone(), status: words::STATUSES[a.status], ..GameDraft::default() };
            let lib = self.eng.library.clone();
            let uid = me.uid;
            self.eng.run(async move { lib.add_game(draft).await }, move |a, _, r| {
                if let Some(id) = a.report(r.map_err(Into::into), &format!("Added {title}")) {
                    a.close(uid);
                    a.open_added(id);
                }
            });
        }
        false
    }

    // The list of games is read again after an addition; open the new one when it is there.
    fn open_added(&mut self, id: GameId) {
        let lib = self.eng.library.clone();
        self.eng.run(async move { lib.get_game(id).await }, move |a, _, r| {
            if let Ok(Some(g)) = r {
                a.games.insert(id, Rc::new(g));
                a.open_game(id, None);
            }
        });
    }

    // `from` is the pop-up to close once a program is chosen.
    fn choose_program(&mut self, from: u64) {
        self.eng.run(pick("Choose the game's executable", "Programs", &["exe"]), move |a, _, p| {
            let Some(p) = p else { return };
            a.close(from);
            a.open(Kind::AddPc(PcSheet::new(p.into_string())));
        });
    }

    pub fn pc_body(&mut self, ui: &mut Ui, s: &mut PcSheet, me: Me) -> bool {
        let t = self.t;
        let (left, r) = halves(ui);
        let (file, dir) = s.place();
        self.add_head(ui, r.min, "Add a PC game", "Check the match, then add it with its cover.");
        // The program being linked.
        let chip = rr(r.left(), r.top() + 66.0, r.width(), 52.0);
        let p = ui.painter().clone();
        fill(&p, chip, t.round(), t.surface2);
        icon(&p, "gamepad", pos2(chip.left() + 24.0, chip.center().y), 20.0, t.accent_hi);
        block(&p, chip.min + vec2(48.0, 8.0), chip.width() - 60.0, 1, file, St(14.0, SEMI, t.ink));
        block(&p, chip.min + vec2(48.0, 28.0), chip.width() - 60.0, 1, dir, St(12.5, REG, t.ink3));

        let again = btn("Search again").icon("search").h(42.0);
        let bw = again.width(&p);
        let y = chip.bottom() + 14.0;
        let bar = rr(r.left(), y, r.width() - bw - 10.0, 42.0);
        let x = field_at(ui, &t, bar, "title", &mut s.title, "Title", "pencil", false);
        s.typed |= x.changed();
        let enter = x.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        if again.at(ui, &t, pos2(r.right() - bw, y), "again").clicked() || enter {
            // Until the results are in, nothing is chosen: the old choice is not what was asked for.
            s.typed = false;
            s.look.chosen = None;
            let (uid, path, q) = (me.uid, s.path.clone(), s.title.trim().to_string());
            self.later(move |a| {
                if q.is_empty() {
                    a.look_match(uid, None, Some(path), 0);
                } else {
                    a.look_match(uid, Some(q), None, 0);
                }
            });
        }
        // A chosen game that is already in the library gets this program.
        let have = s.look.chosen.and_then(|i| s.look.list.get(i)).filter(|f| s.stands_for(&f.game.name));
        let have = have.and_then(|f| self.owned(f.game.id)).and_then(|id| self.games.get(&id).cloned());
        let (note, ink) = match &have {
            Some(g) if g.installed => ("Already on this PC. It will start with this program from now on.", t.accent_hi),
            Some(_) => ("Already in your library. This program will be linked to it.", t.accent_hi),
            None => (s.look.note.as_str(), t.ink2),
        };
        block(&p, pos2(r.left(), y + 56.0), r.width(), 2, note, St(13.0, SEMI, ink));
        let rows = Rect::from_min_max(pos2(r.left() - 8.0, y + 82.0), pos2(r.right() + 12.0, r.bottom() - FOOT));
        let mut own = ui.new_child(UiBuilder::new().max_rect(rows));
        own.set_clip_rect(rows.intersect(ui.clip_rect()));
        ScrollArea::vertical().id_salt("matches").auto_shrink(false).show(&mut own, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for i in 0..s.look.list.len() {
                let f = s.look.list[i].clone();
                let (x, row) = self.find_row(ui, &f, s.look.chosen == Some(i), 90.0);
                if self.owned(f.game.id).is_some() {
                    self.tag(ui, row, "In library");
                }
                if x.clicked() {
                    s.look.chosen = Some(i);
                    s.title = f.game.name;
                    s.typed = false;
                }
            }
            ui.add_space(8.0);
        });

        let title = s.title.trim().to_string();
        let found = s.look.chosen.and_then(|i| s.look.list.get(i)).cloned();
        let sub = found.as_ref().map_or_else(|| file_words(&title), crate::discover::about);
        self.add_stage(ui, left, found.as_ref().and_then(|f| f.cover.as_deref()), &title, &sub);
        let ok = !title.is_empty() && !s.busy;
        let (word, sign) = match (s.busy, &have) {
            (true, _) => ("Adding...", "plus"),
            (false, Some(_)) => ("Link game", "link"),
            (false, None) => ("Add game", "plus"),
        };
        let b = btn(word).icon(sign).kind(Bk::Primary).h(42.0).enabled(ok);
        if self.add_foot(ui, r, None, b) {
            s.busy = true;
            // The typed title wins; the chosen match still brings its cover unless it is already in the library.
            let link = have.is_some();
            let game = found.and_then(|f| {
                if link || f.game.name == title {
                    return Some(f.game);
                }
                let free = self.owned(f.game.id).is_none();
                let mut g = f.game;
                g.name.clone_from(&title);
                free.then_some(g)
            });
            let (e, path, uid) = (self.eng.clone(), s.path.clone(), me.uid);
            self.eng.run(async move { e.add_pc_game(path, title, game).await }, move |a, _, r| {
                if let Some(Kind::AddPc(p)) = a.kind_of(uid) {
                    p.busy = false;
                }
                let ok = r.as_ref().map_or_else(
                    |_| String::new(),
                    |g| {
                        let did = if g.linked { "Linked" } else { "Added" };
                        format!("{did} {}. Press Play to launch and track it.", g.title)
                    },
                );
                if let Some(g) = a.report(r, &ok) {
                    a.close(uid);
                    a.open_added(g.id);
                }
            });
        }
        btn("Cancel")
            .kind(Bk::Ghost)
            .h(42.0)
            .at(ui, &t, pos2(r.left() - 14.0, r.bottom() - FOOT + 16.0), "no")
            .clicked()
    }
}

fn file_words(title: &str) -> String {
    if title.is_empty() { "Looking for its name and cover..." } else { "No cover chosen. You can add one later." }
        .into()
}

#[cfg(test)]
mod tests {
    use super::PcSheet;

    #[test]
    fn a_path_splits_into_file_and_folder() {
        assert_eq!(PcSheet::new("D:\\Games\\RDR2\\rdr2.exe".into()).place(), ("rdr2.exe", "D:\\Games\\RDR2"));
        assert_eq!(PcSheet::new("rdr2.exe".into()).place(), ("rdr2.exe", ""));
    }

    #[test]
    fn a_title_of_your_own_is_a_separate_game() {
        let mut s = PcSheet::new("gta6.exe".into());
        // Searched for, not typed over the choice.
        s.title = "gta 6".into();
        assert!(s.stands_for("Grand Theft Auto VI"));
        s.typed = true;
        assert!(!s.stands_for("Grand Theft Auto VI"));
        s.title = "Grand Theft Auto VI ".into();
        assert!(s.stands_for("Grand Theft Auto VI"));
    }
}
