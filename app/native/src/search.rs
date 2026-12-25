// search.rs - One search bar for every page, and the finder it opens where there is no list to filter.

use crate::app::{App, Page};
use crate::gfx::*;
use crate::kit::*;
use crate::library::to_top;
use crate::pics::Cut;
use crate::sheets::{Kind as SheetKind, Me, PickSheet};
use crate::theme::{black, fade, mix, white, T};
use crate::words;
use egui::{pos2, vec2, Align2, Color32, Key, Painter, Pos2, Rect, ScrollArea, Sense, Ui, UiBuilder};
use moodex_library::GameView;
use std::rc::Rc;

const ROW: f32 = 60.0;

// Key names drawn as little keys, ending at `right`. Returns where they begin.
fn keycaps(p: &Painter, t: &T, right: Pos2, keys: &[&str], ink: Color32) -> f32 {
    let mut x = right.x;
    for k in keys.iter().rev() {
        let w = width_of(p, k, St(11.0, SEMI, ink)) + 12.0;
        let r = rr(x - w, right.y - 10.0, w, 20.0);
        fill(p, r.translate(vec2(0.0, 1.5)), 5.0, fade(ink, 0.22));
        fill(p, r, 5.0, mix(t.surface3, ink, 0.06));
        center_text(p, r, k, St(11.0, SEMI, ink));
        x -= w + 4.0;
    }
    x + 4.0
}

// How well a game fits lower-case letters, 0 being best; None when it does not.
fn rank(title: &str, genres: &[String], q: &str) -> Option<u8> {
    let title = title.to_lowercase();
    if title.starts_with(q) {
        Some(0)
    } else if title.split_whitespace().any(|w| w.starts_with(q)) {
        Some(1)
    } else if title.contains(q) {
        Some(2)
    } else {
        genres.iter().any(|g| g.to_lowercase().contains(q)).then_some(3)
    }
}

impl App {
    // Whether the page on screen has a list that the bar filters directly.
    fn searchable(&self) -> bool {
        matches!(self.page, Page::Library | Page::Pc | Page::Discover)
    }

    // Ctrl+K and Ctrl+F: into the bar where it filters the page, else the finder.
    pub fn search_key(&mut self) {
        if self.searchable() {
            self.find_focus = true;
        } else {
            self.open(SheetKind::find());
        }
    }

    pub fn search_bar(&mut self, ui: &mut Ui, r: Rect, on_art: bool) {
        let t = self.t;
        let page = self.page;
        let p = ui.painter().clone();
        let round = r.height() / 2.0;
        let cy = r.center().y;
        let wide = r.width() > 150.0;
        let live = wide && self.searchable();
        let edit = ui.scope_id().with(("search", page));
        let base = ui.scope_id().with("search-bar");
        let press = (!live).then(|| hit(ui, r, "find", "Search games"));
        let focused = live && ui.memory(|m| m.has_focus(edit));
        let f = switch(ui.ctx(), base.with("f"), focused, 0.18);
        let h = switch(ui.ctx(), base.with("h"), ui.rect_contains_pointer(r), 0.15);
        let ink2 = if on_art { white(0.86) } else { t.ink2 };

        if f > 0.0 {
            shadow(&p, r, 0.0, 18.0, fade(t.accent, 0.5 * f));
        }
        let ground = if on_art { black(0.45 + 0.14 * h) } else { mix(t.surface2, t.surface3, 0.6 * h) };
        fill(&p, r, round, ground);
        stroke(&p, r, round, 1.0 + 0.6 * f, mix(if on_art { white(0.16) } else { t.line2 }, t.accent_hi, f));
        let lens = pos2(r.left() + round, cy);
        let disc = if on_art { white(0.14) } else { t.surface3 };
        p.circle_filled(lens, round - 5.0, mix(disc, t.accent, f.max(0.35 * h)));
        if page == Page::Discover && self.disc.loading && !self.disc.q.trim().is_empty() {
            spinner(&p, lens, round - 12.0, mix(ink2, Color32::WHITE, f));
        } else {
            icon(&p, "search", lens, 15.0 + f, mix(ink2, Color32::WHITE, f));
        }

        let left = r.left() + r.height() + 6.0;
        let caps = r.width() >= 200.0;
        if let Some(x) = press {
            ring(&p, &x, r, round, &t);
            if wide {
                text(&p, pos2(left, cy), Align2::LEFT_CENTER, "Search games", St(14.0, MED, ink2));
            }
            if caps {
                keycaps(&p, &t, pos2(r.right() - 14.0, cy), &["Ctrl", "K"], t.ink2);
            }
            if x.on_hover_text("Search games (Ctrl+K)").clicked() {
                self.open(SheetKind::find());
            }
            return;
        }

        let mut q = match page {
            Page::Discover => std::mem::take(&mut self.disc.q),
            _ => std::mem::take(&mut self.shelf(page == Page::Pc).query),
        };
        let mut right = r.right() - 14.0;
        let mut changed = false;
        if q.is_empty() {
            if caps && !focused {
                right = keycaps(&p, &t, pos2(right, cy), &["Ctrl", "K"], t.ink2) - 8.0;
            }
        } else {
            let c = pos2(r.right() - round, cy);
            if dot(ui, c, 24.0, "close", "Clear search", t.surface3, t.ink, "clear").clicked() {
                q.clear();
                changed = true;
                self.find_focus = true;
            }
            right = c.x - 20.0;
            if page != Page::Discover && r.width() >= 230.0 {
                let s = self.shelf(page == Page::Pc);
                let found = if s.loaded { format!("{} found", s.ids.len()) } else { String::new() };
                right = text(&p, pos2(right, cy), Align2::RIGHT_CENTER, &found, St(12.5, MED, t.ink2)).left() - 8.0;
            }
        }
        let hint = match page {
            Page::Library => "Search your library",
            Page::Pc => "Search PC games",
            _ if r.width() < 300.0 => "Search all games",
            _ => "Search 800,000+ games",
        };
        let inner = Rect::from_min_max(pos2(left, r.top()), pos2(right.max(left + 40.0), r.bottom()));
        let x = edit_at(ui, &t, inner, edit, &mut q, hint, 14.0, false);
        changed |= x.changed();
        if std::mem::take(&mut self.find_focus) {
            x.request_focus();
        }
        if x.lost_focus() && !q.is_empty() && ui.input(|i| i.key_pressed(Key::Escape)) {
            q.clear();
            changed = true;
        }
        match page {
            Page::Discover => self.disc.q = q,
            _ => self.shelf(page == Page::Pc).query = q,
        }
        if changed {
            to_top(ui.ctx());
            match page {
                Page::Discover => self.discover_reset(300),
                _ => self.load_shelf(page == Page::Pc),
            }
        }
    }

    // Library games for a few typed letters, best first; the most played when nothing is typed.
    pub fn matching(&self, q: &str) -> Vec<Rc<GameView>> {
        let q = q.trim().to_lowercase();
        let mut list: Vec<(u8, Rc<GameView>)> =
            self.games.values().filter_map(|g| Some((rank(&g.title, &g.genres, &q)?, Rc::clone(g)))).collect();
        list.sort_by(|a, b| {
            a.0.cmp(&b.0).then(b.1.minutes.total_cmp(&a.1.minutes)).then_with(|| a.1.title.cmp(&b.1.title))
        });
        list.into_iter().map(|x| x.1).collect()
    }

    // Search everything: the library first, then the same words online.
    pub fn find_body(&mut self, ui: &mut Ui, p: &mut PickSheet, me: Me) -> bool {
        const HEAD: f32 = 72.0;
        const FOOT: f32 = 46.0;
        let t = self.t;
        let typed = !p.q.trim().is_empty();
        let mut list = self.matching(&p.q);
        let all = list.len();
        // Few enough that searching online stays in sight below them.
        list.truncate(if typed { 5 } else { 7 });
        let rows = list.len() + usize::from(typed);
        let room = ui.ctx().content_rect().height() - 70.0;
        let label = 38.0;
        let h = (HEAD + label + rows.max(1) as f32 * ROW + 10.0 + FOOT).min(room).min(600.0);
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
        let paint = ui.painter().clone();

        let (up, down, enter) = ui.input_mut(|i| {
            let none = egui::Modifiers::NONE;
            (i.consume_key(none, Key::ArrowUp), i.consume_key(none, Key::ArrowDown), i.key_pressed(Key::Enter))
        });
        let lens = pos2(r.left() + 44.0, r.top() + HEAD / 2.0);
        light(&paint, Rect::from_center_size(lens, vec2(150.0, 110.0)), crate::theme::glow(t.accent, 0.3 * me.k));
        paint.circle_filled(lens, 20.0, t.accent);
        icon(&paint, "search", lens, 19.0, Color32::WHITE);
        let inner = Rect::from_min_max(pos2(r.left() + 80.0, r.top()), pos2(r.right() - 64.0, r.top() + HEAD));
        let id = ui.scope_id().with("q");
        let x = edit_at(ui, &t, inner, id, &mut p.q, "What are you looking for?", 20.0, false);
        // Asked before the box takes the keyboard back, which would hide the answer.
        let enter = enter && x.lost_focus();
        if me.fresh || enter {
            x.request_focus();
        }
        if x.changed() {
            p.at = 0;
        }
        // The accent runs along the line as the pop-up opens, then fades out to the right.
        let y = r.top() + HEAD;
        hairline(&paint, r.left(), r.right(), y, t.line);
        let line = rr(r.left(), y - 1.0, r.width() * me.k, 2.0);
        grad(&paint, line, false, &[(0.0, t.accent_hi), (1.0, fade(t.accent_hi, 0.0))]);

        let head = match (typed, list.len()) {
            (false, _) => "Your most played".to_string(),
            (true, 0) => "Nothing in your library".to_string(),
            (true, n) if n < all => format!("Best {n} of {all} in your library"),
            (true, n) => format!("{n} in your library"),
        };
        text(&paint, pos2(r.left() + 24.0, y + 14.0), Align2::LEFT_TOP, &head, St(13.0, SEMI, t.ink2));
        p.at = (p.at + usize::from(down)).saturating_sub(usize::from(up)).min(rows.saturating_sub(1));
        let mut chosen = (enter && rows > 0).then_some(p.at);
        let area = Rect::from_min_max(pos2(r.left() + 14.0, y + label), pos2(r.right() - 14.0, r.bottom() - FOOT));
        let mut own = ui.new_child(UiBuilder::new().max_rect(area));
        own.set_clip_rect(area.expand2(vec2(14.0, 0.0)).intersect(ui.clip_rect()));
        ScrollArea::vertical().id_salt("found").auto_shrink(false).show(&mut own, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for i in 0..rows {
                let on = i == p.at;
                let game = list.get(i);
                let name = game.map_or_else(|| format!("Search online for \"{}\"", p.q.trim()), |g| g.title.clone());
                let (x, q) = crate::sheets::row(ui, &t, ("found", i), &name, on);
                if (up || down) && on {
                    x.scroll_to_me(None);
                }
                let pic = rr(q.left() + 8.0, q.top() + 9.0, 74.0, 42.0);
                let side = if on { 96.0 } else { 30.0 };
                if let Some(g) = game {
                    let shot = self.pics.get(g.cover_key.as_deref(), Cut::Row);
                    picture(ui.painter(), &t, shot, pic, 5.0, &g.title);
                    let sub = format!("{} played, {}", g.playtime, words::status(g.status));
                    crate::sheets::row_words(ui, &t, q, &name, &sub, side);
                    if !on {
                        ui.painter().circle_filled(pos2(q.right() - 18.0, q.center().y), 4.0, t.status(g.status));
                    }
                } else {
                    fill(ui.painter(), pic, 5.0, fade(t.accent, 0.2));
                    icon(ui.painter(), "globe", pic.center(), 20.0, t.accent_hi);
                    crate::sheets::row_words(ui, &t, q, &name, "More than 800,000 games in Discover", side);
                }
                if on {
                    let at = pos2(q.right() - 14.0, q.center().y);
                    keycaps(ui.painter(), &t, at, &["Enter"], t.ink);
                }
                if x.clicked() {
                    chosen = Some(i);
                }
            }
            ui.add_space(10.0);
        });

        let fy = r.bottom() - FOOT;
        hairline(&paint, r.left(), r.right(), fy, t.line);
        let mut fx = r.right() - 24.0;
        for (key, what) in [("Esc", "close"), ("Enter", "open"), ("Arrows", "move")] {
            let c = fy + FOOT / 2.0;
            let w = text(&paint, pos2(fx, c), Align2::RIGHT_CENTER, what, St(12.5, REG, t.ink2)).left();
            fx = keycaps(&paint, &t, pos2(w - 7.0, c), &[key], t.ink2) - 18.0;
        }
        let all = words::count(self.games.len(), "game");
        text(&paint, pos2(r.left() + 24.0, fy + FOOT / 2.0), Align2::LEFT_CENTER, &all, St(12.5, REG, t.ink2));

        match chosen {
            Some(i) if i < list.len() => self.open_game(list[i].id, None),
            Some(_) => {
                self.disc.q = p.q.trim().to_string();
                self.go(Page::Discover);
                self.discover_reset(0);
            }
            None => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::rank;

    #[test]
    fn titles_come_before_genres() {
        let g = vec!["Role-playing".to_string()];
        assert_eq!(rank("Red Dead Redemption 2", &g, "red"), Some(0));
        assert_eq!(rank("Red Dead Redemption 2", &g, "dead"), Some(1));
        assert_eq!(rank("Red Dead Redemption 2", &g, "demp"), Some(2));
        assert_eq!(rank("Red Dead Redemption 2", &g, "role"), Some(3));
        assert_eq!(rank("Red Dead Redemption 2", &g, "forza"), None);
        assert_eq!(rank("Anything", &[], ""), Some(0));
    }
}
