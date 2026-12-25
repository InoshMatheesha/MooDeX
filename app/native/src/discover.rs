// discover.rs - Trending, upcoming, popular and search on RAWG, loading further pages while you scroll.

use crate::app::{App, Page, Tone};
use crate::engine::{Find, Found};
use crate::error::{ApiError, ApiResult};
use crate::gfx::*;
use crate::kit::*;
use crate::library::to_top;
use crate::pics::Cut;
use crate::sheets::Kind as SheetKind;
use crate::theme::{fade, mix};
use egui::{pos2, vec2, Align2, Color32, Pos2, Rect, Ui, UiBuilder};
use moodex_core::{GameId, Status};
use moodex_rawg::Endpoint;
use std::collections::HashSet;
use std::time::Duration;

#[derive(Default)]
pub struct Discover {
    feed: usize,
    pub q: String,
    page: u32,
    pub list: Vec<Find>,
    more: bool,
    pub loading: bool,
    started: bool,
    err: Option<ApiError>,
    gen: u64,
    task: Option<tokio::task::AbortHandle>,
    born: f64,
    adding: HashSet<i64>,
}

impl Discover {
    // The first feed, unless Discover is showing something else.
    pub fn trending(&self) -> &[Find] {
        if self.feed == 0 && self.q.trim().is_empty() {
            &self.list
        } else {
            &[]
        }
    }

    #[cfg(feature = "tour")]
    pub fn demo(&mut self, list: Vec<Find>) {
        (self.list, self.started, self.page) = (list, true, 1);
    }
}

const FEEDS: [&str; 3] = ["Trending", "Upcoming", "Popular"];

impl App {
    pub fn discover_entered(&mut self) {
        if !self.disc.started {
            self.disc.started = true;
            self.discover_reset(0);
        }
        self.disc.born = self.now;
    }

    // Newer results arrived for what is on screen: swap them in quietly.
    pub fn discover_refreshed(&mut self) {
        if self.disc.started && self.disc.q.trim().is_empty() && self.disc.page <= 1 && !self.disc.loading {
            self.discover_load(1, 0);
        }
    }

    pub fn discover_reset(&mut self, wait_ms: u64) {
        self.disc.list.clear();
        self.disc.err = None;
        self.disc.born = self.now;
        self.discover_load(1, wait_ms);
    }

    fn discover_load(&mut self, page: u32, wait_ms: u64) {
        let d = &mut self.disc;
        d.gen += 1;
        d.loading = true;
        if let Some(t) = d.task.take() {
            t.abort();
        }
        let (gen, feed, q, e) = (d.gen, d.feed, d.q.trim().to_string(), self.eng.clone());
        let work = async move {
            tokio::time::sleep(Duration::from_millis(wait_ms)).await;
            if !q.is_empty() {
                return e.search(&q, page).await;
            }
            let ep = match feed {
                0 => Endpoint::Trending { page },
                1 => Endpoint::Upcoming { page },
                _ => Endpoint::Popular { page },
            };
            let p = e.rawg.page(ep).await?;
            e.decorate(p).await
        };
        let task = self.eng.run(work, move |a, _, r: ApiResult<Found>| {
            let now = a.now;
            let d = &mut a.disc;
            if d.gen != gen {
                return;
            }
            d.loading = false;
            match r {
                Ok(f) => {
                    if page == 1 {
                        if d.list.is_empty() {
                            d.born = now;
                        }
                        d.list.clear();
                    }
                    let have: HashSet<i64> = d.list.iter().map(|x| x.game.id).collect();
                    d.list.extend(f.list.into_iter().filter(|x| !have.contains(&x.game.id)));
                    d.more = f.more;
                    d.page = page;
                    d.err = None;
                }
                Err(e) if d.list.is_empty() => d.err = Some(e),
                Err(e) => {
                    d.more = false;
                    a.toast_bad(e.message);
                }
            }
        });
        self.disc.task = Some(task);
    }

    // The library game for a RAWG id, if it was added.
    pub fn owned(&self, rawg: i64) -> Option<GameId> {
        self.games.values().find(|g| g.rawg_id == Some(rawg)).map(|g| g.id)
    }

    pub fn add_find(&mut self, f: &Find, status: Status) {
        if !self.disc.adding.insert(f.game.id) {
            return;
        }
        let (e, g, name, rawg) = (self.eng.clone(), f.game.clone(), f.game.name.clone(), f.game.id);
        self.eng.run(async move { e.add_found(g, status).await }, move |a, _, r| {
            a.disc.adding.remove(&rawg);
            match r {
                Ok(id) => {
                    a.disc.list.iter_mut().filter(|x| x.game.id == rawg).for_each(|x| x.owned = Some(id));
                    a.toast(format!("Added {name} to your library"), Tone::Good);
                }
                Err(e) => a.toast_bad(format!("Could not add {name}: {}", e.message)),
            }
        });
    }

    pub fn adding(&self, rawg: i64) -> bool {
        self.disc.adding.contains(&rawg)
    }

    pub fn discover_page(&mut self, ui: &mut Ui, area: Rect) {
        let t = self.t;
        let pad = if t.marquee { self.pad(area.width()) } else { 28.0 };
        let (x, w) = (area.left() + pad, area.width() - pad * 2.0);
        let y = area.top() + if t.marquee { crate::shell::BAR + 14.0 } else { 10.0 };
        let head = self.page_head(ui, pos2(x, y), "Discover", "");
        let ty = y + head + if t.marquee { 12.0 } else { 14.0 };
        let items = FEEDS.map(|f| (f, None));
        let now = self.disc.q.trim().is_empty().then_some(self.disc.feed);
        if let (Some(i), _) = tabs(ui, &t, pos2(x, ty), "feeds", &items, now) {
            self.disc.feed = i;
            self.disc.q.clear();
            to_top(ui.ctx());
            self.discover_reset(0);
        }
        let top = ty + if t.marquee { 40.0 } else { 44.0 };
        if t.marquee {
            hairline(ui.painter(), x, x + w, top, t.line);
        }
        let list = Rect::from_min_max(pos2(area.left(), top + 1.0), area.max);
        if self.disc.list.is_empty() {
            self.discover_blank(ui, list);
            return;
        }
        ui.scope_builder(UiBuilder::new().id_salt("list").max_rect(list), |ui| {
            ui.set_clip_rect(list.intersect(ui.clip_rect()));
            self.scroller(ui, list, |a, ui, o| {
                let gap = 20.0;
                let cols = ((w + gap) / 280.0).floor().max(2.0);
                let cw = (w - gap * (cols - 1.0)) / cols;
                let ch = cw * 9.0 / 16.0;
                let row = ch + 92.0;
                let first = o.y + 24.0;
                let rows = a.disc.list.len().div_ceil(cols as usize);
                for i in 0..a.disc.list.len() {
                    let (c, l) = (i % cols as usize, i / cols as usize);
                    let r = rr(x + c as f32 * (cw + gap), first + l as f32 * row, cw, ch);
                    if ui.is_rect_visible(r.expand2(vec2(0.0, row))) {
                        a.find_card(ui, r, i, c, l);
                    }
                }
                let end = first + rows as f32 * row;
                if a.disc.more && !a.disc.loading && end < ui.clip_rect().bottom() + row * 2.0 {
                    let next = a.disc.page + 1;
                    a.discover_load(next, 0);
                }
                if a.disc.loading {
                    spinner(ui.painter(), pos2(area.center().x, end + 16.0), 11.0, a.t.ink3);
                }
                end - o.y + 48.0
            });
        });
    }

    fn discover_blank(&mut self, ui: &mut Ui, r: Rect) {
        let t = self.t;
        let c = pos2(r.center().x, r.top() + r.height() * 0.32);
        if self.disc.loading || !self.disc.started {
            spinner(ui.painter(), c + vec2(0.0, 30.0), 14.0, t.ink3);
            return;
        }
        let (title, body, kind) = match &self.disc.err {
            Some(e) if e.kind == "no_key" => ("Discover needs a RAWG source", e.message.clone(), 1),
            Some(e) if e.kind == "offline" => ("You're offline", e.message.clone(), 2),
            Some(e) => ("Discover is unavailable", e.message.clone(), 2),
            None if self.disc.q.trim().is_empty() => ("No results", "Nothing here right now.".into(), 2),
            None => ("No results", format!("Nothing on RAWG matches \"{}\".", self.disc.q.trim()), 0),
        };
        centered(ui.painter(), c.x, c.y, 600.0, title, St(26.0, HEAVY, t.ink));
        centered(ui.painter(), c.x, c.y + 44.0, 460.0, &body, St(15.0, REG, t.ink2));
        if kind > 0 {
            let b = if kind == 1 { btn("Open Settings").kind(Kind::Primary) } else { btn("Try again").icon("refresh") };
            let b = b.h(44.0);
            let w = b.width(ui.painter());
            if b.at(ui, &t, pos2(c.x - w / 2.0, c.y + 100.0), "blank").clicked() {
                if kind == 1 {
                    self.set.show_discover();
                    self.go(Page::Settings);
                } else {
                    self.discover_reset(0);
                }
            }
        }
    }

    fn find_card(&mut self, ui: &mut Ui, r: Rect, i: usize, col: usize, line: usize) {
        let t = self.t;
        let f = self.disc.list[i].clone();
        let ctx = ui.ctx();
        let delay = if line < 4 { 0.03 * col as f32 + 0.07 * line as f32 } else { 0.0 };
        let k = if line < 4 { ease(since(ctx, self.disc.born, delay, 0.4)) } else { 1.0 };
        let r = r.translate(vec2(0.0, 26.0 * (1.0 - k)));
        let mut p = ui.painter().clone();
        p.multiply_opacity(k);
        let x = hit(ui, r, ("find", f.game.id), &f.game.name);
        if x.gained_focus() {
            x.scroll_to_me(None);
        }
        let l = lean(ui, &x, r, 0.2);
        let shot = self.pics.get(f.cover.as_deref(), Cut::Small);
        card3d(&p, &t, shot, r, l, &f.game.name);
        ring(&p, &x, r, 9.0, &t);
        if let Some(m) = f.game.metacritic {
            let pose = Pose { rx: l.rx, ry: l.ry, lift: 42.0 * l.hover, dist: 900.0, ..Pose::flat(r) };
            score(&p, pose.at(1.0 - 27.0 / r.width(), 22.0 / r.height(), 16.0 * l.hover), m);
        }
        let y = r.bottom() + 12.0;
        let owned = f.owned.filter(|id| self.games.contains_key(id)).or_else(|| self.owned(f.game.id));
        let busy = self.adding(f.game.id);
        let name = if owned.is_some() { "In library" } else { "Add" };
        let b = btn(name).small().enabled(!busy).kind(if owned.is_some() { Kind::Ghost } else { Kind::Plain });
        let bw = b.width(&p);
        let pressed = ui
            .scope_builder(UiBuilder::new().id_salt(("add", f.game.id)).max_rect(r), |ui| {
                ui.multiply_opacity(k);
                b.at(ui, &t, pos2(r.right() - bw, y), "b").clicked()
            })
            .inner;
        block(&p, pos2(r.left(), y), r.width() - bw - 12.0, 1, &f.game.name, St(14.5, SEMI, t.ink));
        block(&p, pos2(r.left(), y + 21.0), r.width() - bw - 12.0, 1, &about(&f), St(12.5, REG, t.ink2));
        if pressed {
            match owned {
                Some(id) => self.open_game(id, Some(r)),
                None => self.add_find(&f, Status::Backlog),
            }
        }
        if x.clicked() {
            self.open_from(SheetKind::detail(f), Some(r));
        }
    }
}

// "2018, Action, RPG"
pub fn about(f: &Find) -> String {
    let year = f.game.released.as_deref().and_then(|d| d.get(..4)).unwrap_or("TBA").to_string();
    std::iter::once(year).chain(f.game.genres.iter().take(2).cloned()).collect::<Vec<_>>().join(", ")
}

// Metacritic score, coloured the way the site does.
fn score(p: &egui::Painter, c: Pos2, m: i64) {
    let col = match m {
        75.. => Color32::from_rgb(74, 190, 92),
        50..=74 => Color32::from_rgb(240, 190, 60),
        _ => Color32::from_rgb(240, 96, 84),
    };
    let r = Rect::from_center_size(c, vec2(34.0, 24.0));
    fill(p, r, 6.0, fade(mix(Color32::BLACK, col, 0.12), 0.9));
    stroke(p, r, 6.0, 1.0, col);
    text(p, c, Align2::CENTER_CENTER, &m.to_string(), St(13.0, BOLD, col));
}
