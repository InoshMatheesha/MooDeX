// dash_original.rs - The dashboard of the original look in one window: status cards, totals, podium, recent games.

use crate::app::App;
use crate::gfx::*;
use crate::kit::*;
use crate::pics::Cut;
use crate::sheets::Kind as SheetKind;
use crate::theme::{black, fade, mix, white, GOLD};
use crate::words;
use egui::{pos2, vec2, Align2, Color32, Pos2, Rect, Ui};
use moodex_library::{DashboardView, GameView};

// Heights of the rows, with the space below each.
const STATUS: f32 = 96.0;
const BAR_H: f32 = 48.0;
const STATS: f32 = 146.0;
const PODIUM_WORDS: f32 = 80.0;
const MINI: f32 = 64.0;

impl App {
    pub fn dash_original(&mut self, ui: &mut Ui, area: Rect) {
        let Some(d) = self.dash.clone() else {
            spinner(ui.painter(), area.center(), 14.0, self.t.ink3);
            return;
        };
        if d.stats.total == 0 {
            self.welcome(ui, area);
            return;
        }
        self.scroller(ui, area, |a, ui, o| {
            let t = a.t;
            let pad = 28.0;
            let (x, w) = (o.x + pad, area.width() - pad * 2.0);
            let k = a.enter(ui.ctx(), 0.0);
            let end = o.y + area.height().max(540.0);
            let mut y = o.y + 4.0 + 12.0 * (1.0 - k);
            let r = text(ui.painter(), pos2(x, y), Align2::LEFT_TOP, "Dashboard", St(26.0, BOLD, t.ink));
            let hello = format!("{} Here's your gaming overview.", words::greeting());
            text(
                ui.painter(),
                pos2(r.right() + 16.0, r.bottom() - 5.0),
                Align2::LEFT_BOTTOM,
                &hello,
                St(14.0, REG, t.ink2),
            );
            y += 46.0;
            // Pictures take what height is left; in a low window the podium becomes a row of small cards.
            let recent = !d.recently_played.is_empty();
            let fixed = STATUS + BAR_H + STATS + if recent { 32.0 + MINI + 14.0 } else { 0.0 };
            let left = end - y - fixed - 32.0 - PODIUM_WORDS - 16.0;
            let most = (w - 28.0) / 3.0 * 9.0 / 16.0;
            let tall = left >= 90.0;
            // Spare height in a tall window spreads between the rows.
            let air = if tall { ((left - most) / 4.0).clamp(0.0, 14.0) } else { 0.0 };
            y = a.status_cards(ui, pos2(x, y), w, &d) + air;
            y = mix_bar(ui, &t, pos2(x, y), w, &d, k) + air;
            y = a.stat_cards(ui, pos2(x, y), w, &d) + air;
            if !d.most_played.is_empty() {
                y = if tall {
                    a.podium(ui, pos2(x, y), w, left.min(most), &d)
                } else {
                    a.mini_row(ui, pos2(x, y), w, "Most played", &d.most_played)
                } + air;
            }
            if recent {
                a.mini_row(ui, pos2(x, y), w, "Recently played", &d.recently_played);
            }
            end - o.y
        });
    }

    fn status_cards(&mut self, ui: &mut Ui, at: Pos2, w: f32, d: &DashboardView) -> f32 {
        let t = self.t;
        let s = &d.stats;
        let cw = (w - 14.0 * 3.0) / 4.0;
        let up = ease(since(ui.ctx(), self.page_at, 0.05, 0.9));
        for (i, (st, n)) in words::STATUSES.into_iter().zip([s.playing, s.completed, s.backlog, s.dropped]).enumerate()
        {
            let k = ease(since(ui.ctx(), self.page_at, 0.05 * i as f32, 0.4));
            let r = rr(at.x + i as f32 * (cw + 14.0), at.y + 14.0 * (1.0 - k), cw, STATUS - 14.0);
            let c = t.status(st);
            let x = hit(ui, r, ("status", i), &format!("{}: {n} games, show them", words::status(st)));
            let h = warm(ui, &x);
            let p = ui.painter();
            fill(p, r, 12.0, mix(t.surface, c, 0.07 + 0.05 * h));
            stroke(p, r, 12.0, 1.0, fade(c, 0.4 + 0.35 * h));
            ring(p, &x, r, 12.0, &t);
            text(p, r.min + vec2(18.0, 11.0), Align2::LEFT_TOP, words::status(st), St(13.5, SEMI, t.ink2));
            text(
                p,
                r.min + vec2(18.0, 25.0),
                Align2::LEFT_TOP,
                &((n as f32 * up).round() as usize).to_string(),
                St(26.0, BOLD, t.ink),
            );
            let pct = (n * 100).checked_div(s.total).unwrap_or(0);
            text(p, r.min + vec2(18.0, 58.0), Align2::LEFT_TOP, &format!("{pct}% of library"), St(12.5, REG, t.ink3));
            icon(p, words::status_icon(st), pos2(r.right() - 32.0, r.center().y), 30.0 + 3.0 * h, c);
            if x.clicked() {
                self.show_status(Some(st));
            }
        }
        at.y + STATUS
    }

    fn stat_cards(&mut self, ui: &mut Ui, at: Pos2, w: f32, d: &DashboardView) -> f32 {
        let t = self.t;
        let s = &d.stats;
        let cw = (w - 28.0) / 3.0;
        let h = STATS - 18.0;
        let days = s.total_minutes / 1440.0;
        let rating = s.average_rating.map_or("none yet".to_string(), |r| format!("{r:.1} of 5"));
        let about = if days >= 1.0 { format!("About {days:.1} days") } else { "Under a day".into() };
        let cards = [
            (
                "gamepad",
                "Total games",
                words::number(s.total as u64),
                format!("{} installed. Average rating {rating}.", s.installed),
            ),
            (
                "clock",
                "Playtime",
                s.total_playtime.clone(),
                format!("{about} over {}.", words::count(s.total_sessions as usize, "session")),
            ),
        ];
        for (i, (ico, name, big, foot)) in cards.into_iter().enumerate() {
            let r = rr(at.x + i as f32 * (cw + 14.0), at.y, cw, h);
            let p = ui.painter();
            fill(p, r, 12.0, t.surface);
            stroke(p, r, 12.0, 1.0, t.line2);
            let c = if i == 0 { t.accent_hi } else { Color32::from_rgb(96, 165, 250) };
            fill(p, rr(r.left() + 18.0, r.top() + 14.0, 34.0, 34.0), 9.0, fade(c, 0.16));
            icon(p, ico, r.min + vec2(35.0, 31.0), 19.0, c);
            text(p, r.min + vec2(63.0, 31.0), Align2::LEFT_CENTER, name, St(14.0, SEMI, t.ink2));
            text(p, r.min + vec2(18.0, 55.0), Align2::LEFT_TOP, &big, St(28.0, BOLD, t.ink));
            block(p, r.min + vec2(18.0, 96.0), cw - 36.0, 1, &foot, St(13.0, REG, t.ink3));
        }
        let r = rr(at.x + 2.0 * (cw + 14.0), at.y, cw, h);
        let name = d.goat.as_ref().map_or("Choose your G.O.A.T. game", |g| g.title.as_str());
        let x = hit(ui, r, "goat", name);
        let k = warm(ui, &x);
        let p = ui.painter().clone();
        match &d.goat {
            Some(g) => {
                let shot = self.pics.get(g.cover_key.as_deref(), Cut::Wide);
                picture(&p, &t, shot, r, 12.0, &g.title);
                p.add(egui::epaint::RectShape::filled(r, cr(12.0), black(0.5 - 0.08 * k)));
                let wide = width_of(&p, "My G.O.A.T. game", St(13.0, SEMI, GOLD)) + 42.0;
                fill(&p, rr(r.left() + 12.0, r.top() + 11.0, wide, 28.0), 8.0, black(0.6));
                text(&p, r.min + vec2(40.0, 25.0), Align2::LEFT_CENTER, "My G.O.A.T. game", St(13.0, SEMI, GOLD));
                block(&p, r.min + vec2(18.0, h - 60.0), cw - 36.0, 1, &g.title, St(19.0, BOLD, Color32::WHITE));
                text(
                    &p,
                    r.min + vec2(18.0, h - 34.0),
                    Align2::LEFT_TOP,
                    &format!("{} played", g.playtime),
                    St(13.0, REG, white(0.85)),
                );
            }
            None => {
                fill(&p, r, 12.0, t.surface);
                text(&p, r.min + vec2(40.0, 25.0), Align2::LEFT_CENTER, "My G.O.A.T. game", St(13.0, SEMI, t.star));
                block(
                    &p,
                    r.min + vec2(18.0, 54.0),
                    cw - 36.0,
                    2,
                    "Crown your all-time favourite",
                    St(17.0, BOLD, t.ink),
                );
                text(
                    &p,
                    r.min + vec2(18.0, h - 34.0),
                    Align2::LEFT_TOP,
                    "Click to choose one game.",
                    St(13.0, REG, t.ink2),
                );
            }
        }
        icon(&p, "crown", r.min + vec2(26.0, 25.0), 16.0, GOLD);
        stroke(&p, r, 12.0, 1.0, fade(GOLD, 0.35 + 0.4 * k));
        ring(&p, &x, r, 12.0, &t);
        if d.goat.is_some() {
            let c = pos2(r.right() - 28.0, r.top() + 26.0);
            if dot(ui, c, 32.0, "pencil", "Change G.O.A.T.", black(0.5), Color32::WHITE, "goat-edit").clicked() {
                self.open(SheetKind::goat());
            }
        }
        if x.clicked() {
            match &d.goat {
                Some(g) => self.open_game(g.id, Some(r)),
                None => self.open(SheetKind::goat()),
            }
        }
        at.y + STATS
    }

    // Gold, silver and bronze, with each game's share of all playtime.
    fn podium(&mut self, ui: &mut Ui, at: Pos2, w: f32, ph: f32, d: &DashboardView) -> f32 {
        let t = self.t;
        let y = self.section(ui, at, "Most played");
        let cw = (w - 28.0) / 3.0;
        let all = d.stats.total_minutes.max(1.0);
        let names = ["1st place", "2nd place", "3rd place"];
        for (i, g) in d.most_played.iter().take(3).enumerate() {
            let r = rr(at.x + i as f32 * (cw + 14.0), y, cw, ph + PODIUM_WORDS);
            if !ui.is_rect_visible(r) {
                continue;
            }
            let x = hit(ui, r, ("podium", i), &format!("{}: {}, {}", names[i], g.title, g.playtime));
            let h = warm(ui, &x);
            let r = r.translate(vec2(0.0, -3.0 * h));
            let p = ui.painter().clone();
            shadow(&p, r, 8.0, 18.0, black(0.35 * h));
            fill(&p, r, 12.0, t.surface);
            let shot = self.pics.get(g.cover_key.as_deref(), Cut::Wide);
            picture(
                &p.with_clip_rect(p.clip_rect().intersect(rr(r.left(), r.top(), cw, ph))),
                &t,
                shot,
                rr(r.left(), r.top(), cw, ph + 12.0),
                12.0,
                &g.title,
            );
            let medal = [GOLD, Color32::from_rgb(208, 216, 230), Color32::from_rgb(222, 150, 96)][i.min(2)];
            pill(&p, r.min + vec2(12.0, 12.0), names[i], Color32::from_rgb(30, 22, 10), medal);
            stroke(&p, r, 12.0, 1.0, mix(t.line, t.line2, h));
            ring(&p, &x, r, 12.0, &t);
            let ty = r.top() + ph + 10.0;
            let pt = text(&p, pos2(r.right() - 14.0, ty), Align2::RIGHT_TOP, &g.playtime, St(13.5, REG, t.ink2));
            block(&p, pos2(r.left() + 14.0, ty), pt.left() - r.left() - 26.0, 1, &g.title, St(15.0, SEMI, t.ink));
            let share = (g.minutes / all) as f32;
            let bar = rr(r.left() + 14.0, ty + 27.0, cw - 28.0, 4.0);
            fill(&p, bar, 2.0, t.surface3);
            fill(&p, rr(bar.left(), bar.top(), (bar.width() * share).max(4.0), 4.0), 2.0, t.accent_hi);
            text(
                &p,
                pos2(r.left() + 14.0, ty + 38.0),
                Align2::LEFT_TOP,
                &crate::dash::share_words(share),
                St(12.0, REG, t.ink3),
            );
            if x.clicked() {
                self.open_game(g.id, Some(rr(r.left(), r.top(), cw, ph)));
            }
        }
        y + ph + PODIUM_WORDS + 16.0
    }

    // Small cards in one row: picture on the left, name and playtime beside it.
    fn mini_row(&mut self, ui: &mut Ui, at: Pos2, w: f32, title: &str, list: &[GameView]) -> f32 {
        let t = self.t;
        let y = self.section(ui, at, title);
        let n = ((w + 14.0) / 250.0).floor().clamp(3.0, 6.0) as usize;
        let cw = (w - 14.0 * (n - 1) as f32) / n as f32;
        for (i, g) in list.iter().take(n).enumerate() {
            let r = rr(at.x + i as f32 * (cw + 14.0), y, cw, MINI);
            let x = hit(ui, r, (title, i), &format!("{}, {}", g.title, g.playtime));
            let h = warm(ui, &x);
            let p = ui.painter().clone();
            fill(&p, r, 10.0, mix(t.surface, t.surface2, h));
            stroke(&p, r, 10.0, 1.0, mix(t.line, t.line2, h));
            ring(&p, &x, r, 10.0, &t);
            let pic = rr(r.left() + 7.0, r.top() + 7.0, 88.0, MINI - 14.0);
            let shot = self.pics.get(g.cover_key.as_deref(), Cut::Row);
            picture(&p, &t, shot, pic, 6.0, &g.title);
            let (tx, tw) = (pic.right() + 11.0, r.right() - pic.right() - 20.0);
            block(&p, pos2(tx, r.top() + 13.0), tw, 1, &g.title, St(14.0, SEMI, t.ink));
            let s = format!("{}, {}", words::ago(g.last_played.as_deref()), g.playtime);
            block(&p, pos2(tx, r.top() + 34.0), tw, 1, &s, St(12.5, REG, t.ink2));
            if x.clicked() {
                self.open_game(g.id, Some(pic));
            }
        }
        y + MINI + 14.0
    }

    pub fn page_head(&mut self, ui: &mut Ui, at: Pos2, title: &str, sub: &str) -> f32 {
        let t = self.t;
        let k = self.enter(ui.ctx(), 0.0);
        let size = if t.marquee { 38.0 } else { 26.0 };
        let r = text(
            ui.painter(),
            at + vec2(0.0, 12.0 * (1.0 - k)),
            Align2::LEFT_TOP,
            title,
            St(size, HEAVY, fade(t.ink, k)),
        );
        if !sub.is_empty() {
            text(
                ui.painter(),
                pos2(r.right() + 14.0, r.bottom() - size * 0.22),
                Align2::LEFT_BOTTOM,
                sub,
                St(14.0, REG, fade(t.ink2, k)),
            );
        }
        r.height()
    }
}

// The library's make-up as one bar of coloured parts.
fn mix_bar(ui: &Ui, t: &crate::theme::T, at: Pos2, w: f32, d: &DashboardView, k: f32) -> f32 {
    let s = &d.stats;
    let parts = [s.playing, s.completed, s.backlog, s.dropped];
    let all: usize = parts.iter().sum::<usize>().max(1);
    let shown = parts.iter().filter(|n| **n > 0).count().max(1);
    let room = (w - 3.0 * (shown - 1) as f32) * k;
    let (mut x, mut lx) = (at.x, at.x);
    let p = ui.painter();
    for (st, n) in words::STATUSES.into_iter().zip(parts) {
        if n > 0 {
            let pw = room * n as f32 / all as f32;
            fill(p, rr(x, at.y, pw, 8.0), 4.0, t.status(st));
            x += pw + 3.0;
        }
        p.circle_filled(pos2(lx + 4.0, at.y + 23.0), 4.0, t.status(st));
        let r = text(
            p,
            pos2(lx + 14.0, at.y + 23.0),
            Align2::LEFT_CENTER,
            &format!("{} {n}", words::status(st)),
            St(12.5, REG, t.ink2),
        );
        lx = r.right() + 20.0;
    }
    at.y + BAR_H
}
