// settings.rs - Settings: the two looks, colour themes, tracking, folders, Discover, data, updates and About.

use crate::app::{App, Tone};
use crate::engine::{pick, pick_folder, pick_save};
use crate::error::ApiError;
use crate::gfx::*;
use crate::keys;
use crate::kit::*;
use crate::library::to_top;
use crate::pics::{Cut, Shot};
use crate::sheets::{Kind as SheetKind, V1Sheet};
use crate::theme::{fade, mix, GOLD, T};
use crate::words;
use egui::{pos2, vec2, Align2, Color32, Key, Painter, Pos2, Rect, Sense, Ui, UiBuilder};
use serde_json::json;
use std::collections::HashMap;

#[derive(Default)]
pub struct SettingsPage {
    tab: usize,
    at: f64,
    // Text being typed into number boxes, until it is committed.
    nums: HashMap<&'static str, String>,
    proxy: Option<String>,
    key: String,
    pub key_set: bool,
    testing: bool,
    scanning: bool,
}

const TABS: [(&str, &str); 8] = [
    ("Appearance", "palette"),
    ("General", "sliders"),
    ("Game folders", "folder"),
    ("Play tracking", "clock"),
    ("Discover", "discover"),
    ("Your data", "database"),
    ("Updates", "refresh"),
    ("About", "info"),
];

const THEMES: [(&str, &str, &str); 6] = [
    ("classic", "Classic", "The look's own colours."),
    ("dark", "Dark", "Layered slate surfaces."),
    ("black", "Black", "True black, made for OLED."),
    ("grey", "Grey", "Soft graphite."),
    ("light", "Light", "Bright, for daytime."),
    ("system", "System", "Follows Windows."),
];

const LINKS: [(&str, &str, &str, &str); 4] = [
    ("up-right", "Source code", "github.com/InoshMatheesha/MooDeX", "https://github.com/InoshMatheesha/MooDeX"),
    ("tag", "Release notes", "What changed in each version", "https://github.com/InoshMatheesha/MooDeX/releases"),
    ("globe", "Website", "moodex-web.vercel.app", "https://moodex-web.vercel.app"),
    ("flag", "Report a problem", "Opens a new GitHub issue", "https://github.com/InoshMatheesha/MooDeX/issues/new"),
];

impl SettingsPage {
    pub fn show_discover(&mut self) {
        self.tab = 4;
    }
}

impl App {
    // Whether a personal key is stored; the key itself is never kept here.
    pub fn load_key_state(&mut self) {
        if cfg!(feature = "tour") {
            return;
        }
        let work = async { tokio::task::spawn_blocking(|| keys::get_user_key().is_some()).await.unwrap_or(false) };
        self.eng.run(work, |a, _, on| a.set.key_set = on);
    }

    #[cfg(feature = "tour")]
    pub fn settings_tab(&mut self, i: usize) {
        self.set.tab = i;
        self.set.at = self.now;
    }

    pub fn open_path(&mut self, what: &str) {
        if let Err(e) = open::that_detached(what) {
            self.toast_bad(format!("Could not open it: {e}"));
        }
    }

    pub fn settings_page(&mut self, ui: &mut Ui, area: Rect) {
        let t = self.t;
        let pad = if t.marquee { self.pad(area.width()) } else { 28.0 };
        let x = area.left() + pad;
        let y = area.top() + if t.marquee { crate::shell::BAR + 14.0 } else { 10.0 };
        let head = self.page_head(ui, pos2(x, y), "Settings", "");
        // The original look already has a menu at the side, so its sections go across the top.
        let (body, top) = if t.marquee {
            let top = y + head + 26.0;
            let left = x + self.side_tabs(ui, pos2(x - 10.0, top)) + 26.0;
            (Rect::from_min_max(pos2(left, area.top() + crate::shell::BAR), area.max), top)
        } else {
            let low = self.top_tabs(ui, pos2(x, y + head + 12.0), area.width() - pad * 2.0);
            hairline(ui.painter(), x, area.right() - pad, low, t.line);
            (Rect::from_min_max(pos2(x, low + 1.0), area.max), low + 24.0)
        };
        let widest = if t.marquee { 820.0 } else { 960.0 };
        ui.scope_builder(UiBuilder::new().id_salt(("body", self.set.tab)).max_rect(body), |ui| {
            ui.set_clip_rect(body.intersect(ui.clip_rect()));
            let k = ease(since(ui.ctx(), self.set.at.max(self.page_at), 0.04, 0.34));
            self.scroller(ui, body, |a, ui, o| {
                ui.multiply_opacity(k);
                let w = (body.width() - pad).min(widest);
                let from = pos2(o.x, top + (o.y - body.top()) + 16.0 * (1.0 - k));
                let b = UiBuilder::new().max_rect(Rect::from_min_size(from, vec2(w, 6000.0)));
                let r = ui.scope_builder(b, |ui| {
                    ui.spacing_mut().item_spacing = vec2(10.0, 12.0);
                    a.settings_tab_body(ui);
                });
                r.response.rect.bottom() - o.y + 48.0
            });
        });
    }

    fn show_tab(&mut self, ui: &Ui, i: usize) {
        if self.set.tab != i {
            self.set.tab = i;
            self.set.at = self.now;
            to_top(ui.ctx());
        }
    }

    // The sections as a list at the side. Returns its width.
    fn side_tabs(&mut self, ui: &mut Ui, at: Pos2) -> f32 {
        let t = self.t;
        let side = 196.0;
        let base = ui.scope_id().with("set-nav");
        let my = glide(ui.ctx(), base, self.set.tab as f32 * 44.0, 18.0);
        fill(ui.painter(), rr(at.x, at.y + my, side, 40.0), t.round(), t.surface2);
        for (i, (name, ico)) in TABS.into_iter().enumerate() {
            let r = rr(at.x, at.y + i as f32 * 44.0, side, 40.0);
            let hx = hit(ui, r, ("tab", i), name);
            let on = self.set.tab == i;
            let c = if on { t.ink } else { mix(t.ink2, t.ink, warm(ui, &hx)) };
            icon(ui.painter(), ico, pos2(r.left() + 22.0, r.center().y), 17.0, if on { t.accent_hi } else { c });
            text(ui.painter(), pos2(r.left() + 42.0, r.center().y), Align2::LEFT_CENTER, name, St(14.0, SEMI, c));
            if i == 6 && self.updates.found.is_some() {
                ui.painter().circle_filled(pos2(r.right() - 16.0, r.center().y), 4.0, t.ok);
            }
            ring(ui.painter(), &hx, r, t.round(), &t);
            if hx.clicked() {
                self.show_tab(ui, i);
            }
        }
        side
    }

    // The sections in one row, with a line gliding under the open one. Returns the row's bottom.
    fn top_tabs(&mut self, ui: &mut Ui, at: Pos2, width: f32) -> f32 {
        const H: f32 = 44.0;
        const ICON: f32 = 25.0;
        let t = self.t;
        let p = ui.painter().clone();
        let words = TABS.map(|(name, _)| width_of(&p, name, St(14.0, SEMI, t.ink)));
        let text_w: f32 = words.iter().sum();
        let (n, gaps) = (TABS.len() as f32, TABS.len() as f32 - 1.0);
        // Symbols are dropped before the words get cramped.
        let ico_w = if text_w + ICON * n + 18.0 * gaps <= width { ICON } else { 0.0 };
        let gap = ((width - text_w - ico_w * n) / gaps).clamp(8.0, 30.0);
        let mut x = at.x;
        let mut line = (at.x, 0.0);
        for (i, (name, ico)) in TABS.into_iter().enumerate() {
            let w = ico_w + words[i];
            let r = rr(x, at.y, w, H);
            let hx = hit(ui, r.expand2(vec2(gap / 2.0, 0.0)), ("tab", i), name);
            let on = self.set.tab == i;
            let c = if on { t.ink } else { mix(t.ink2, t.ink, warm(ui, &hx)) };
            if ico_w > 0.0 {
                icon(&p, ico, pos2(x + 8.0, r.center().y), 16.0, if on { t.accent_hi } else { c });
            }
            text(&p, pos2(x + ico_w, r.center().y), Align2::LEFT_CENTER, name, St(14.0, SEMI, c));
            if i == 6 && self.updates.found.is_some() {
                p.circle_filled(pos2(r.right() + 4.0, r.center().y - 8.0), 3.0, t.ok);
            }
            ring(&p, &hx, r.expand2(vec2(5.0, -6.0)), 6.0, &t);
            if on {
                line = (x, w);
            }
            if hx.clicked() {
                self.show_tab(ui, i);
            }
            x += w + gap;
        }
        let base = ui.scope_id().with("set-line");
        // Measured from the page's edge, so the line stays put when the window changes size.
        let lx = at.x + glide(ui.ctx(), base.with("x"), line.0 - at.x, 18.0);
        let lw = glide(ui.ctx(), base.with("w"), line.1, 18.0);
        fill(&p, rr(lx, at.y + H - 2.0, lw, 3.0), 1.5, t.accent_hi);
        at.y + H
    }

    fn settings_tab_body(&mut self, ui: &mut Ui) {
        match self.set.tab {
            0 => self.set_appearance(ui),
            1 => self.set_general(ui),
            2 => self.set_folders(ui),
            3 => self.set_tracking(ui),
            4 => self.set_discover(ui),
            5 => self.set_data(ui),
            6 => self.set_updates(ui),
            _ => self.set_about(ui),
        }
    }

    fn part(&self, ui: &mut Ui, title: &str, help: &str) {
        let t = self.t;
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
        text(ui.painter(), r.left_center(), Align2::LEFT_CENTER, title, St(18.0, WIDE, t.ink));
        if !help.is_empty() {
            ui.add_space(-4.0);
            note(ui, &t, help);
        }
    }

    // ---------- appearance ----------

    fn set_appearance(&mut self, ui: &mut Ui) {
        let t = self.t;
        self.part(
            ui,
            "Look",
            "Switch between the new cinematic design and the one MooDeX started with. It changes straight away.",
        );
        let w = ui.available_width();
        let gap = 18.0;
        let cw = (w - gap) / 2.0;
        let ch = cw * 0.6;
        let key = self
            .dash
            .as_ref()
            .and_then(|d| d.recently_played.first().or(d.goat.as_ref()).or(d.most_played.first()))
            .and_then(|g| g.cover_key.clone());
        let art = self.pics.get(key.as_deref(), Cut::Wide);
        let (r, _) = ui.allocate_exact_size(vec2(w, ch + 66.0), Sense::hover());
        let looks = [
            ("marquee", "Marquee", "Your last game fills the top, tall posters below."),
            ("original", "Original", "The sidebar design with status cards."),
        ];
        for (i, (id, name, about)) in looks.into_iter().enumerate() {
            let on = self.s.look == id;
            let q = rr(r.left() + i as f32 * (cw + gap), r.top(), cw, ch);
            let x = self.choice(ui, q, name, about, on, ("look", i));
            let theme = T::new(id, &self.s.theme, !t.dark);
            let p = ui.painter_at(q.shrink(1.0));
            if id == "marquee" {
                mini_marquee(&p, &theme, q.shrink(1.0), art);
            } else {
                mini_original(&p, &theme, q.shrink(1.0), art);
            }
            self.choice_edge(ui, q, on, &x);
            if x.clicked() && !on {
                self.set_setting("look", json!(id));
            }
        }
        ui.add_space(8.0);
        self.part(ui, "Colours", "");
        let cw = (w - gap * 2.0) / 3.0;
        let ch = cw * 0.5;
        let (r, _) = ui.allocate_exact_size(vec2(w, (ch + 66.0) * 2.0 + 10.0), Sense::hover());
        for (i, (id, name, about)) in THEMES.into_iter().enumerate() {
            let on = self.s.theme == id;
            let q = rr(r.left() + (i % 3) as f32 * (cw + gap), r.top() + (i / 3) as f32 * (ch + 76.0), cw, ch);
            let x = self.choice(ui, q, name, about, on, ("theme", i));
            if id == "system" {
                for (j, half) in ["dark", "light"].into_iter().enumerate() {
                    let part =
                        rr(q.left() + 1.0 + j as f32 * (cw / 2.0 - 1.0), q.top() + 1.0, cw / 2.0 - 1.0, ch - 2.0);
                    mini_colours(&ui.painter_at(part), &T::new(&self.s.look, half, false), q.shrink(1.0));
                }
            } else {
                mini_colours(&ui.painter_at(q.shrink(1.0)), &T::new(&self.s.look, id, false), q.shrink(1.0));
            }
            self.choice_edge(ui, q, on, &x);
            if x.clicked() && !on {
                self.set_setting("theme", json!(id));
            }
        }
        ui.add_space(4.0);
        self.part(ui, "Motion", "");
        let help = "Page transitions, 3D covers and the moving G.O.A.T. stage. Turn it off for a still, lighter app.";
        self.flip(ui, "Animations", help, "animations", self.s.animations, true);
    }

    fn choice(&self, ui: &Ui, q: Rect, name: &str, about: &str, on: bool, id: (&str, usize)) -> egui::Response {
        let t = self.t;
        let all = Rect::from_min_max(q.min, q.max + vec2(0.0, 58.0));
        let x = ui.interact(all, ui.scope_id().with(id), Sense::click());
        let label = format!("{name}. {about}");
        x.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, &label));
        if x.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let p = ui.painter();
        text(p, pos2(q.left() + 2.0, q.bottom() + 12.0), Align2::LEFT_TOP, name, St(14.5, SEMI, t.ink));
        block(p, pos2(q.left() + 2.0, q.bottom() + 33.0), q.width() - 4.0, 1, about, St(12.5, REG, t.ink2));
        x
    }

    fn choice_edge(&self, ui: &Ui, q: Rect, on: bool, x: &egui::Response) {
        let t = self.t;
        let k = switch(ui.ctx(), x.id.with("on"), on, 0.2);
        let h = warm(ui, x);
        // Cover the square corners of the miniature, then draw the frame.
        let p = ui.painter();
        p.rect_stroke(q, cr(10.0), egui::Stroke::new(8.0, t.bg), egui::StrokeKind::Outside);
        stroke(p, q, 10.0, 1.0 + 1.5 * k, mix(mix(t.line2, t.ink3, h), t.accent_hi, k));
        if k > 0.01 {
            let c = pos2(q.right() - 18.0, q.top() + 18.0);
            p.circle_filled(c, 11.0 * k, t.accent);
            icon(p, "check", c, 13.0, fade(Color32::WHITE, k));
        }
        ring(p, x, q, 10.0, &t);
    }

    fn flip(&mut self, ui: &mut Ui, title: &str, help: &str, key: &'static str, on: bool, enabled: bool) {
        if toggle(ui, &self.t, title, help, on, enabled) {
            self.set_setting(key, json!(!on));
        }
    }

    // ---------- the rest ----------

    fn set_general(&mut self, ui: &mut Ui) {
        self.part(ui, "General", "");
        let s = self.s.clone();
        let help = "Closing the window keeps MooDeX running in the tray, so playtime is still recorded.";
        self.flip(ui, "Minimize to tray", help, "minimize_to_tray", s.minimize_to_tray, true);
        let help = "Start MooDeX when you sign in to Windows.";
        self.flip(ui, "Launch at startup", help, "launch_at_startup", s.launch_at_startup, true);
        let help = "When launched at startup, stay in the tray.";
        self.flip(ui, "Start minimized", help, "start_minimized", s.start_minimized, s.launch_at_startup);
    }

    fn set_folders(&mut self, ui: &mut Ui) {
        let t = self.t;
        self.part(
            ui,
            "Game folders",
            "Pick the folders your games are installed in. MooDeX finds each game's executable, adds it with a matching \
             cover, and watches the folders: new installs appear by themselves, and games you remove leave My PC Games \
             but keep their playtime in My Library.",
        );
        let folders = self.s.scan_folders.clone();
        if folders.is_empty() {
            note(
                ui,
                &t,
                "No folders yet. Add the one your games install into, for example D:\\Games or a SteamLibrary.",
            );
        }
        for f in &folders {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::hover());
            fill(ui.painter(), r, t.round(), t.surface);
            icon(ui.painter(), "folder", pos2(r.left() + 22.0, r.center().y), 17.0, t.accent_hi);
            block(
                ui.painter(),
                pos2(r.left() + 44.0, r.center().y - 9.0),
                r.width() - 150.0,
                1,
                f,
                St(14.0, MED, t.ink),
            );
            let b = btn("Remove").kind(Kind::Ghost).small();
            let bw = b.width(ui.painter());
            if b.at(ui, &t, pos2(r.right() - bw - 8.0, r.center().y - 16.0), ("rm", f)).clicked() {
                let rest: Vec<&String> = folders.iter().filter(|x| *x != f).collect();
                self.set_setting("scan_folders", json!(rest));
            }
        }
        ui.horizontal(|ui| {
            if btn("Add folder").icon("plus").kind(Kind::Primary).show(ui, &t).clicked() {
                self.eng.run(pick_folder("Choose a folder that contains your games"), |a, _, dir| {
                    let Some(dir) = dir else { return };
                    let mut all = a.s.scan_folders.clone();
                    if all.iter().any(|x| x.eq_ignore_ascii_case(dir.as_str())) {
                        return;
                    }
                    all.push(dir.into_string());
                    a.toast("Scanning for games...", Tone::Info);
                    a.set_setting("scan_folders", json!(all));
                });
            }
            let ready = !folders.is_empty() && !self.set.scanning;
            if btn("Scan now").icon("refresh").enabled(ready).show(ui, &t).clicked() {
                self.set.scanning = true;
                let sc = self.eng.scanner.clone();
                self.eng.run(async move { sc.scan_now().await }, |a, _, r| {
                    a.set.scanning = false;
                    match r {
                        // Found games are announced by the scan itself.
                        Some(r) if r.added.is_empty() && r.linked.is_empty() => {
                            a.toast(format!("No new games in {}", words::count(r.scanned, "folder")), Tone::Info);
                        }
                        Some(_) => {}
                        None => a.toast_bad("The game scanner is not running."),
                    }
                });
            }
            let n = self.s.scan_ignored.len();
            if n > 0 {
                let name = format!("Allow {} again", words::count(n, "removed game"));
                if btn(&name).kind(Kind::Ghost).show(ui, &t).clicked() {
                    self.set_setting("scan_ignored", json!([]));
                }
            }
        });
        note(ui, &t, "Games you delete from MooDeX are remembered and not added again. Steam libraries are found through steamapps\\common.");
    }

    // A whole number with limits, saved when you leave the box or press Enter.
    fn number(&mut self, ui: &mut Ui, title: &str, key: &'static str, now: u64, lo: u64, hi: u64) {
        let t = self.t;
        ui.horizontal(|ui| {
            let mut v = self.set.nums.get(key).cloned().unwrap_or_else(|| now.to_string());
            let x = field(ui, &t, key, &mut v, "", 110.0, "");
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::hover());
            text(ui.painter(), r.left_center() + vec2(4.0, 0.0), Align2::LEFT_CENTER, title, St(14.0, MED, t.ink));
            if x.changed() {
                self.set.nums.insert(key, v.clone());
            }
            if x.lost_focus() || (x.has_focus() && ui.input(|i| i.key_pressed(Key::Enter))) {
                if let Some(v) = self.set.nums.remove(key) {
                    match v.trim().parse::<u64>() {
                        Ok(n) if n == now => {}
                        Ok(n) if (lo..=hi).contains(&n) => self.set_setting(key, json!(n)),
                        _ => self.toast_bad(format!("{title}: enter a whole number between {lo} and {hi}.")),
                    }
                }
            }
        });
    }

    fn set_tracking(&mut self, ui: &mut Ui) {
        let t = self.t;
        self.part(ui, "Play tracking", "");
        let (min, stub) = (self.s.min_session_seconds, self.s.stub_threshold_seconds);
        self.number(ui, "Ignore sessions shorter than this many seconds", "min_session_seconds", min, 0, 3600);
        self.number(
            ui,
            "Seconds a launcher may run before it counts as the game",
            "stub_threshold_seconds",
            stub,
            1,
            600,
        );
        note(
            ui,
            &t,
            "If a launched game exits sooner than that and has a separate detection executable, MooDeX keeps the session \
             open and watches for the real game. Steam, Epic and Ubisoft launchers work this way.",
        );
    }

    fn set_discover(&mut self, ui: &mut Ui) {
        let t = self.t;
        self.part(ui, "Discover", "Game details and covers come from RAWG.");
        let kinds = ["proxy", "user", "none"];
        let names = ["MooDeX proxy (no key needed)", "My own RAWG API key", "Off, local library only"];
        let now = kinds.iter().position(|k| *k == self.s.rawg_key_source).unwrap_or(0);
        label(ui, &t, "Source");
        ui.horizontal(|ui| {
            if let Some(i) = select(ui, &t, "source", &names, now, 320.0) {
                self.set_setting("rawg_key_source", json!(kinds[i]));
            }
            if btn("Test connection").enabled(!self.set.testing).show(ui, &t).clicked() {
                self.set.testing = true;
                let rawg = self.eng.rawg.clone();
                self.eng.run(async move { rawg.popular(1).await }, |a, _, r| {
                    a.set.testing = false;
                    match r {
                        Ok(p) => a.toast(format!("RAWG is reachable ({} results)", p.results.len()), Tone::Good),
                        Err(e) => a.toast_bad(format!("RAWG test failed: {}", ApiError::from(e).message)),
                    }
                });
            }
        });
        if now == 0 {
            label(ui, &t, "Proxy address");
            ui.horizontal(|ui| {
                let mut v = self.set.proxy.clone().unwrap_or_else(|| self.s.rawg_proxy_url.clone());
                if field(ui, &t, "proxy", &mut v, "https://your-proxy.vercel.app/api/rawg", 420.0, "").changed() {
                    self.set.proxy = Some(v.clone());
                }
                if btn("Save").show(ui, &t).clicked() {
                    self.set.proxy = None;
                    self.set_setting("rawg_proxy_url", json!(v.trim()));
                }
            });
        }
        if now == 1 {
            label(ui, &t, "Personal API key");
            ui.horizontal(|ui| {
                let hint = if self.set.key_set {
                    "Key stored in Windows Credential Manager"
                } else {
                    "Paste your RAWG API key"
                };
                let (r, _) = ui.allocate_exact_size(vec2(380.0, 38.0), Sense::hover());
                field_at(ui, &t, r, "key", &mut self.set.key, hint, "", true);
                let typed = !self.set.key.trim().is_empty();
                if btn("Save key").enabled(typed).show(ui, &t).clicked() {
                    let k = std::mem::take(&mut self.set.key);
                    self.store_key(Some(k), "Key saved to Windows Credential Manager");
                }
                if self.set.key_set && btn("Remove").kind(Kind::Ghost).show(ui, &t).clicked() {
                    self.store_key(None, "Key removed");
                }
            });
        }
        let active = match self.eng.rawg.source_kind() {
            "none" => "Right now Discover is off.",
            "user" => "Right now your own key is used.",
            _ => "Right now the proxy is used.",
        };
        note(ui, &t, &format!("{active} No key is stored in the app or its database; a personal key lives only in Windows Credential Manager."));
    }

    fn store_key(&mut self, key: Option<String>, ok: &'static str) {
        let e = self.eng.clone();
        let on = key.is_some();
        self.eng.run(async move { e.set_rawg_key(key).await }, move |a, _, r| {
            if a.report(r, ok).is_some() {
                a.set.key_set = on;
            }
        });
    }

    fn set_data(&mut self, ui: &mut Ui) {
        let t = self.t;
        self.part(ui, "Your data", "The library is a crash-safe database on this PC, with a backup made every day.");
        ui.horizontal(|ui| {
            if btn("Export library").icon("download").show(ui, &t).clicked() {
                self.export_library();
            }
            if btn("Import export file").icon("upload").show(ui, &t).clicked() {
                let e = self.eng.clone();
                let work = async move {
                    let p = pick("Import MooDeX export", "MooDeX export", &["json"]).await?;
                    Some(e.import(p).await)
                };
                self.eng.run(work, |a, _, r| {
                    if let Some(r) = r.and_then(|r| a.report(r, "")) {
                        a.reload_all();
                        let n = words::count(r.imported, "game");
                        a.toast(format!("Imported {n} ({} already present)", r.skipped), Tone::Good);
                    }
                });
            }
            if btn("Open backups").icon("folder").kind(Kind::Ghost).show(ui, &t).clicked() {
                let d = self.eng.dirs.backups.to_string();
                self.open_path(&d);
            }
        });
        let (mb, days) = (self.s.image_cache_budget_mb, u64::from(self.s.backup_retention_days));
        self.number(
            ui,
            "MB of space for cover pictures (applies on next start)",
            "image_cache_budget_mb",
            mb,
            50,
            20000,
        );
        self.number(ui, "Daily backups kept", "backup_retention_days", days, 1, 90);
        ui.add_space(10.0);
        self.part(ui, "Import from MooDeX v1", "");
        let found = self.eng.dirs.v1_file();
        let (words, name) = match (&found, self.s.v1_import_done) {
            (_, true) => (
                "Your v1 library has been imported. You can run it again; games already present are skipped."
                    .to_string(),
                "Import again",
            ),
            (Some(p), _) => {
                (format!("Found a v1 library at {p}. You'll review everything before it is imported."), "Review import")
            }
            _ => ("No v1 library found in the usual place. You can choose the file yourself.".into(), "Review import"),
        };
        note(ui, &t, &words);
        let kind = if found.is_some() && !self.s.v1_import_done { Kind::Primary } else { Kind::Plain };
        if btn(name).icon("upload").kind(kind).show(ui, &t).clicked() {
            self.open(SheetKind::V1(V1Sheet::default()));
        }
    }

    fn export_library(&mut self) {
        let e = self.eng.clone();
        let d = words::now().date();
        let name = format!("moodex-library-{}-{:02}-{:02}.json", d.year(), u8::from(d.month()), d.day());
        let work = async move {
            let p = pick_save("Export MooDeX library", &name).await?;
            Some(e.export(p).await)
        };
        self.eng.run(work, |a, _, r| {
            if let Some(n) = r.and_then(|r| a.report(r, "")) {
                a.toast(format!("Exported {}", words::count(n, "game")), Tone::Good);
            }
        });
    }

    fn set_updates(&mut self, ui: &mut Ui) {
        let t = self.t;
        self.part(ui, "Updates", &format!("Installed version {}", env!("CARGO_PKG_VERSION")));
        if !self.updates.note.is_empty() {
            let c = match (self.updates.bad, self.updates.found.is_some()) {
                (true, _) => t.bad,
                (_, true) => t.ok,
                _ => t.ink2,
            };
            para(ui, &self.updates.note, St(14.0, MED, c));
        }
        if let Some(g) = self.updates.got.clone() {
            para(ui, &g.words(), St(14.0, MED, t.ink));
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width().min(460.0), 8.0), Sense::hover());
            fill(ui.painter(), r, 4.0, t.surface3);
            let part = g.part().unwrap_or(0.0);
            fill(ui.painter(), rr(r.left(), r.top(), (r.width() * part).max(8.0), 8.0), 4.0, t.accent);
            ui.add_space(6.0);
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(80));
        }
        ui.horizontal(|ui| {
            if let Some(r) = &self.updates.found {
                let own = r.package().is_some();
                let b = if own {
                    btn("Download & install").icon("download")
                } else {
                    btn("Get the update").icon("up-right")
                };
                if b.kind(Kind::Primary).enabled(!self.updates.busy).show(ui, &t).clicked() {
                    if own {
                        self.install_update();
                    } else {
                        self.open_path(LINKS[1].3);
                    }
                }
            }
            if btn("Check for updates").icon("refresh").enabled(!self.updates.busy).show(ui, &t).clicked() {
                self.check_updates();
            }
        });
        if let Some(r) = self.updates.found.clone() {
            heading(ui, &t, &format!("What's new in {}", r.version));
            let notes = r.plain_notes();
            note(ui, &t, if notes.is_empty() { "No release notes." } else { &notes });
        }
        let help = "MooDeX asks GitHub for a newer version when it starts.";
        self.flip(ui, "Check for updates at startup", help, "auto_update_check", self.s.auto_update_check, true);
    }

    fn set_about(&mut self, ui: &mut Ui) {
        let t = self.t;
        let w = ui.available_width();
        let (r, _) = ui.allocate_exact_size(vec2(w, 116.0), Sense::hover());
        if let Some(id) = crate::shell::logo(ui.ctx(), "icon") {
            ui.painter().image(id, rr(r.left(), r.top() + 6.0, 92.0, 92.0), UV, Color32::WHITE);
        }
        if let Some(id) = crate::shell::logo(ui.ctx(), if t.dark { "dark" } else { "light" }) {
            ui.painter().image(id, rr(r.left() + 112.0, r.top() + 4.0, 170.0, 44.0), UV, Color32::WHITE);
        }
        let tag = "Every game you own. Every hour you actually played.";
        text(ui.painter(), r.min + vec2(114.0, 56.0), Align2::LEFT_TOP, tag, St(14.5, REG, t.ink));
        let v = format!(
            "Version {}, build {}, drawn natively in Rust. Made by MoOdY69.",
            env!("CARGO_PKG_VERSION"),
            env!("MOODEX_BUILD_HASH")
        );
        text(ui.painter(), r.min + vec2(114.0, 80.0), Align2::LEFT_TOP, &v, St(13.0, REG, t.ink2));
        ui.spacing_mut().item_spacing.y = 6.0;
        for (i, (ico, title, sub, url)) in LINKS.into_iter().enumerate() {
            let (r, _) = ui.allocate_exact_size(vec2(w, 54.0), Sense::hover());
            let x = hit(ui, r, ("link", i), title);
            let h = warm(ui, &x);
            fill(ui.painter(), r, t.round(), mix(t.surface, t.surface2, h));
            icon(ui.painter(), ico, pos2(r.left() + 26.0, r.center().y), 18.0, t.accent_hi);
            text(ui.painter(), r.min + vec2(52.0, 9.0), Align2::LEFT_TOP, title, St(14.0, SEMI, t.ink));
            text(ui.painter(), r.min + vec2(52.0, 29.0), Align2::LEFT_TOP, sub, St(12.5, REG, t.ink2));
            icon(ui.painter(), "right", pos2(r.right() - 22.0 + 3.0 * h, r.center().y), 16.0, t.ink3);
            ring(ui.painter(), &x, r, t.round(), &t);
            if x.clicked() {
                self.open_path(url);
            }
        }
        ui.add_space(6.0);
        note(ui, &t, "Free and open source. No telemetry. Your library never leaves this PC.");
        if btn("Open logs").kind(Kind::Ghost).small().show(ui, &t).clicked() {
            let d = self.eng.dirs.logs.to_string();
            self.open_path(&d);
        }
    }
}

// ---------- miniatures ----------

fn line(p: &Painter, x: f32, y: f32, w: f32, h: f32, c: Color32) {
    fill(p, rr(x, y, w, h), h / 2.0, c);
}

// The Marquee dashboard in small, with your own last game in it.
fn mini_marquee(p: &Painter, t: &T, r: Rect, art: Option<Shot>) {
    fill(p, r, 0.0, t.bg);
    let night = Color32::from_rgb(8, 10, 17);
    let hero = rr(r.left(), r.top(), r.width(), r.height() * 0.62);
    fill(p, hero, 0.0, night);
    if let Some(s) = art {
        tex(p, s.id, hero, 0.0, cover_uv(s.size, hero), Color32::WHITE);
    }
    grad(p, hero, false, &[(0.0, fade(night, 0.85)), (0.7, fade(night, 0.1)), (1.0, fade(night, 0.0))]);
    let low = Rect::from_min_max(pos2(r.left(), hero.center().y), hero.max);
    grad(p, low, true, &[(0.0, fade(night, 0.0)), (1.0, night)]);
    let u = r.width() / 40.0;
    let x = r.left() + u * 1.6;
    let y = r.top() + u * 1.2;
    line(p, x, y, u * 4.0, u * 0.9, Color32::WHITE);
    line(p, x + u * 5.6, y - u * 0.2, u * 3.2, u * 1.3, Color32::WHITE);
    for i in 0..3 {
        line(p, x + u * (9.8 + 3.4 * i as f32), y + u * 0.15, u * 2.4, u * 0.6, fade(Color32::WHITE, 0.5));
    }
    fill(p, rr(x, hero.bottom() - u * 7.2, u * 13.0, u * 1.8), u * 0.3, Color32::WHITE);
    fill(p, rr(x, hero.bottom() - u * 4.9, u * 9.0, u * 1.8), u * 0.3, Color32::WHITE);
    fill(p, rr(x, hero.bottom() - u * 2.3, u * 4.2, u * 1.7), u * 0.3, t.accent);
    let ph = r.bottom() - hero.bottom() - u * 1.6;
    let pw = ph * 0.75;
    let n = ((r.width() - u * 3.2) / (pw + u)).floor().max(1.0);
    for i in 0..n as usize {
        let q = rr(x + i as f32 * (pw + u), hero.bottom() + u * 0.8, pw, ph);
        fill(
            p,
            q,
            u * 0.4,
            mix(t.surface3, if i == 0 { GOLD } else { t.accent }, if i == 0 { 0.7 } else { 0.12 * (i % 3) as f32 }),
        );
    }
}

// The original dashboard in small.
fn mini_original(p: &Painter, t: &T, r: Rect, art: Option<Shot>) {
    fill(p, r, 0.0, t.bg);
    let u = r.width() / 40.0;
    let side = rr(r.left(), r.top(), u * 8.5, r.height());
    fill(p, side, 0.0, t.bg2);
    line(p, side.left() + u, r.top() + u * 1.3, u * 4.6, u * 0.9, t.ink);
    for i in 0..5 {
        let y = r.top() + u * (4.2 + 2.3 * i as f32);
        if i == 0 {
            fill(p, rr(side.left() + u * 0.7, y - u * 0.55, u * 7.1, u * 1.8), u * 0.4, fade(t.accent, 0.35));
        }
        line(p, side.left() + u * 1.4, y, u * 4.4, u * 0.7, if i == 0 { t.accent_hi } else { t.ink3 });
    }
    let x = side.right() + u * 1.4;
    let w = r.right() - x - u * 1.4;
    line(p, x, r.top() + u * 1.4, u * 7.0, u * 1.0, t.ink);
    let cw = (w - u * 3.0 * 0.8) / 4.0;
    for (i, c) in [t.playing, t.completed, t.backlog, t.dropped].into_iter().enumerate() {
        let q = rr(x + i as f32 * (cw + u * 0.8), r.top() + u * 3.8, cw, u * 3.6);
        fill(p, q, u * 0.5, mix(t.surface, c, 0.1));
        stroke(p, q, u * 0.5, 1.0, fade(c, 0.6));
    }
    let cw = (w - u * 2.0 * 0.8) / 3.0;
    for i in 0..3 {
        let q = rr(x + i as f32 * (cw + u * 0.8), r.top() + u * 8.6, cw, r.bottom() - r.top() - u * 10.0);
        fill(p, q, u * 0.5, t.surface);
        stroke(p, q, u * 0.5, 1.0, t.line2);
        let pic = rr(q.left(), q.top(), cw, q.height() * 0.62);
        match (i, art) {
            (0, Some(s)) => tex(p, s.id, pic, u * 0.5, cover_uv(s.size, pic), Color32::WHITE),
            _ => fill(p, pic, u * 0.5, t.surface3),
        }
        line(p, q.left() + u * 0.7, q.bottom() - u * 2.3, cw * 0.6, u * 0.6, t.ink2);
        line(p, q.left() + u * 0.7, q.bottom() - u * 1.2, cw * 0.4, u * 0.4, t.accent);
    }
}

// A theme's own colours: surface, text and accent.
fn mini_colours(p: &Painter, t: &T, r: Rect) {
    fill(p, r, 0.0, t.bg);
    let u = r.width() / 24.0;
    let c =
        Rect::from_min_max(pos2(r.left() + u * 1.6, r.top() + u * 1.6), pos2(r.right() - u * 1.6, r.bottom() + 20.0));
    fill(p, c, u * 0.6, t.surface);
    stroke(p, c, u * 0.6, 1.0, t.line2);
    let at: Pos2 = c.min + vec2(u * 1.3, u * 1.4);
    line(p, at.x, at.y, u * 8.0, u * 1.0, t.ink);
    line(p, at.x, at.y + u * 2.0, u * 12.0, u * 0.6, t.ink2);
    line(p, at.x, at.y + u * 3.1, u * 10.0, u * 0.6, t.ink3);
    fill(p, rr(at.x, at.y + u * 4.8, u * 4.6, u * 1.7), u * 0.4, t.accent);
    fill(p, rr(at.x + u * 5.4, at.y + u * 4.8, u * 4.6, u * 1.7), u * 0.4, t.surface3);
    for (i, c) in [t.playing, t.completed, t.backlog, t.dropped].into_iter().enumerate() {
        p.circle_filled(pos2(at.x + u * (12.6 + 1.9 * i as f32), at.y + u * 5.65), u * 0.5, c);
    }
}
