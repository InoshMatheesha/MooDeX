// app.rs - The window's state and heartbeat: results from the engine come in, one frame goes out.

use crate::discover::Discover;
use crate::engine::{Engine, Step};
use crate::error::ApiResult;
use crate::gfx::{self, ease, since};
use crate::library::Shelf;
use crate::pics::Pics;
use crate::prefs::Prefs;
use crate::settings::SettingsPage;
use crate::sheets::Sheet;
use crate::theme::T;
use crate::updates::Updates;
use crate::win;
use egui::{Context, Rect, Ui, ViewportCommand};
use moodex_core::{GameFilter, GameId, GamePatch, SortOrder};
use moodex_library::{DashboardView, GameView, LibraryEvent, ScanEvent, Settings};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::mpsc::Receiver;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Page {
    Dash,
    Library,
    Pc,
    Discover,
    Settings,
}

pub const PAGES: [(Page, &str, &str); 5] = [
    (Page::Dash, "Dashboard", "dash"),
    (Page::Library, "My Library", "lib"),
    (Page::Pc, "My PC Games", "pc"),
    (Page::Discover, "Discover", "discover"),
    (Page::Settings, "Settings", "settings"),
];

#[derive(Clone, Copy, PartialEq)]
pub enum Tone {
    Info,
    Good,
    Bad,
}

pub struct Toast {
    pub text: String,
    pub tone: Tone,
    pub born: f64,
    pub secs: f32,
}

pub struct App {
    pub eng: Engine,
    steps: Receiver<Step>,
    pub s: Settings,
    pub t: T,
    goal: T,
    from: T,
    blend_at: f64,
    sys_light: bool,
    sys_at: f64,
    pub now: f64,

    pub games: HashMap<GameId, Rc<GameView>>,
    pub loaded: bool,
    pub dash: Option<DashboardView>,
    pub page: Page,
    pub page_at: f64,
    // How far the page on screen is scrolled; the top bar and backdrop follow it.
    pub scroll: f32,
    pub library: Shelf,
    pub pc: Shelf,
    pub disc: Discover,
    pub set: SettingsPage,
    pub updates: Updates,
    pub sheets: Vec<Sheet>,
    pub next_uid: u64,
    pub toasts: Vec<Toast>,
    pub pics: Pics,
    pub prefs: Prefs,
    pub stale: Stale,
    tray: Option<win::Tray>,
    quit: bool,
    pub calmed_at: f64,
    placed: bool,
    // Started with Windows and set to start minimized: hide once the first frame is drawn.
    tuck: bool,
    // The search bar takes the keyboard on the next frame.
    pub find_focus: bool,
    styled: Option<T>,
    #[cfg(feature = "tour")]
    pub tour: crate::tour::Tour,
}

// Parts waiting to be read again, and parts being read right now.
#[derive(Default)]
pub struct Stale {
    pub ids: HashSet<GameId>,
    pub dash: bool,
    pub lists: bool,
    pub tray: bool,
    busy_games: bool,
    busy_dash: bool,
    busy_tray: bool,
}

impl App {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        eng: Engine,
        steps: Receiver<Step>,
        s: Settings,
        prefs: Prefs,
        quiet: bool,
    ) -> Self {
        let _ = eng.ctx.set(cc.egui_ctx.clone());
        gfx::install_fonts(&cc.egui_ctx);
        win::set_window(cc);
        if quiet {
            win::cloak(true);
        }
        let sys_light = win::light_mode();
        let t = T::new(&s.look, &s.theme, sys_light);
        gfx::set_mode(t.marquee, !s.animations);
        let mut a = Self {
            steps,
            t,
            goal: t,
            from: t,
            blend_at: -9.0,
            sys_light,
            sys_at: 0.0,
            now: 0.0,
            games: HashMap::new(),
            loaded: false,
            dash: None,
            page: Page::Dash,
            page_at: 0.0,
            scroll: 0.0,
            library: Shelf::new(prefs.library),
            pc: Shelf::new(prefs.pc),
            disc: Discover::default(),
            set: SettingsPage::default(),
            updates: Updates::default(),
            sheets: vec![],
            next_uid: 0,
            toasts: vec![],
            pics: Pics::new(eng.clone()),
            prefs,
            stale: Stale::default(),
            tray: if cfg!(feature = "tour") { None } else { win::Tray::new(&eng) },
            quit: false,
            calmed_at: 0.0,
            placed: false,
            tuck: quiet,
            find_focus: false,
            styled: None,
            s,
            eng,
            #[cfg(feature = "tour")]
            tour: crate::tour::Tour::default(),
        };
        a.reload_all();
        a.startup_update_check();
        a.load_key_state();
        a
    }

    // ---------- data ----------

    pub fn reload_all(&mut self) {
        let lib = self.eng.library.clone();
        self.eng.run(async move { lib.list_games(GameFilter::default(), SortOrder::Title).await }, |a, _, r| match r {
            Ok(v) => {
                a.games = v.into_iter().map(|g| (g.id, Rc::new(g))).collect();
                a.loaded = true;
                a.stale.lists = true;
            }
            Err(e) => a.toast_bad(format!("Could not load your library: {e}")),
        });
        self.stale.dash = true;
        self.stale.tray = true;
    }

    pub fn on_library(&mut self, ev: LibraryEvent) {
        match ev {
            LibraryEvent::GamesChanged { ids } => {
                self.stale.ids.extend(ids);
                self.stale.tray = true;
            }
            LibraryEvent::SessionStarted { game_id, .. } | LibraryEvent::SessionEnded { game_id, .. } => {
                self.stale.ids.insert(game_id);
                self.stale.tray = true;
            }
            LibraryEvent::PlaytimeTick { game_id, .. } => {
                self.stale.ids.insert(game_id);
            }
            LibraryEvent::CoverReady { hash, .. } => self.pics.retry(&hash),
            LibraryEvent::SettingsChanged { settings } => self.s = settings,
            LibraryEvent::ScanProgress { .. } | LibraryEvent::RegistryChanged => {}
        }
    }

    pub fn on_scan(&mut self, ev: ScanEvent) {
        let some = |v: &[String]| match v {
            [one] => one.clone(),
            [one, two] => format!("{one} and {two}"),
            [one, rest @ ..] => format!("{one} and {} more", rest.len()),
            [] => String::new(),
        };
        let report = match ev {
            ScanEvent::Started => return,
            ScanEvent::Removed { titles } => {
                let what = some(&titles);
                self.toast(format!("{what} left this PC. Your playtime stays in My Library."), Tone::Info);
                return;
            }
            ScanEvent::Finished { report } => report,
        };
        if !report.added.is_empty() {
            self.toast(format!("Found {}", some(&report.added)), Tone::Good);
        }
        if !report.linked.is_empty() {
            self.toast(format!("Linked {}", some(&report.linked)), Tone::Good);
        }
        for e in report.errors.iter().take(1) {
            self.toast_bad(format!("Scan: {e}"));
        }
    }

    // Read again only what changed, one request of each kind at a time.
    fn refresh(&mut self) {
        if !self.stale.ids.is_empty() && !self.stale.busy_games && self.loaded {
            self.stale.busy_games = true;
            let ids: Vec<GameId> = self.stale.ids.drain().collect();
            let lib = self.eng.library.clone();
            let asked = ids.clone();
            self.eng.run(async move { lib.get_games(asked).await }, move |a, _, r| {
                a.stale.busy_games = false;
                if let Ok(v) = r {
                    for id in ids {
                        a.games.remove(&id);
                    }
                    for g in v {
                        a.games.insert(g.id, Rc::new(g));
                    }
                }
                a.stale.dash = true;
                a.stale.lists = true;
                a.reload_open_game();
            });
        }
        if self.stale.dash && !self.stale.busy_dash {
            (self.stale.dash, self.stale.busy_dash) = (false, true);
            let lib = self.eng.library.clone();
            self.eng.run(async move { lib.dashboard().await }, |a, _, r| {
                a.stale.busy_dash = false;
                match r {
                    Ok(d) => a.dash = Some(d),
                    Err(e) => a.toast_bad(format!("Could not load the dashboard: {e}")),
                }
            });
        }
        if self.stale.lists && self.loaded {
            self.stale.lists = false;
            self.load_shelf(false);
            self.load_shelf(true);
        }
        if self.stale.tray && !self.stale.busy_tray && self.tray.is_some() {
            (self.stale.tray, self.stale.busy_tray) = (false, true);
            let e = self.eng.clone();
            let work = async move {
                // A burst of changes rebuilds the menu once.
                tokio::time::sleep(Duration::from_millis(400)).await;
                win::tray_menu(e).await
            };
            self.eng.run(work, |a, _, m| {
                a.stale.busy_tray = false;
                if let (Some(t), Some(m)) = (&a.tray, m) {
                    t.update(m);
                }
            });
        }
    }

    // ---------- actions ----------

    pub fn go(&mut self, p: Page) {
        if self.page == p {
            return;
        }
        self.page = p;
        self.page_at = self.now;
        self.scroll = 0.0;
        self.shelf_entered(p);
    }

    pub fn toast(&mut self, text: impl Into<String>, tone: Tone) {
        let secs = if tone == Tone::Bad { 7.0 } else { 4.0 };
        self.toasts.push(Toast { text: text.into(), tone, born: self.now, secs });
        if self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
    }

    pub fn toast_bad(&mut self, text: impl Into<String>) {
        self.toast(text, Tone::Bad);
    }

    // Show what went wrong, or `ok` when it worked.
    pub fn report<R>(&mut self, r: ApiResult<R>, ok: &str) -> Option<R> {
        match r {
            Ok(v) => {
                if !ok.is_empty() {
                    self.toast(ok, Tone::Good);
                }
                Some(v)
            }
            Err(e) => {
                self.toast_bad(e.message);
                None
            }
        }
    }

    pub fn set_setting(&mut self, key: &'static str, value: serde_json::Value) {
        let e = self.eng.clone();
        self.eng.run(async move { e.set_setting(key, value).await }, |a, _, r| {
            // The new settings arrive as an event, in the order they were saved.
            a.report(r, "");
        });
    }

    pub fn patch(&mut self, id: GameId, p: GamePatch) {
        let lib = self.eng.library.clone();
        self.eng.run(async move { lib.update_game(id, p).await }, |a, _, r| {
            a.report(r.map_err(Into::into), "");
        });
    }

    pub fn set_goat(&mut self, id: Option<GameId>) {
        let name = id.and_then(|i| self.games.get(&i)).map(|g| g.title.clone());
        let lib = self.eng.library.clone();
        self.eng.run(async move { lib.set_goat(id).await }, move |a, _, r| {
            let ok = name.map_or_else(|| "G.O.A.T. cleared".to_string(), |n| format!("{n} is your G.O.A.T."));
            a.report(r.map_err(Into::into), &ok);
        });
    }

    pub fn play(&mut self, id: GameId) {
        let player = self.eng.player.clone();
        let title = self.games.get(&id).map(|g| g.title.clone()).unwrap_or_default();
        self.eng.run(async move { player.play(id).await }, move |a, _, r| match r {
            Ok(o) => match o.note {
                Some(n) => a.toast(n, Tone::Info),
                None => a.toast(format!("Launching {title}. Playtime is being tracked."), Tone::Good),
            },
            Err(e) => a.toast_bad(e.to_string()),
        });
    }

    pub fn quit(&mut self, ctx: &Context) {
        self.quit = true;
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }

    // True while things may keep moving gently: motion is on, the window is in front, and someone is there.
    pub fn alive(&self, ctx: &Context) -> bool {
        !gfx::calm() && ctx.input(|i| i.focused) && self.now - self.calmed_at < 14.0
    }

    // 0 to 1 as the page on screen arrives, `delay` seconds after it was opened.
    pub fn enter(&self, ctx: &Context, delay: f32) -> f32 {
        ease(since(ctx, self.page_at, delay, 0.42))
    }

    // ---------- frame ----------

    fn looks(&mut self, ctx: &Context) {
        if self.s.theme == "system" && self.now - self.sys_at > 3.0 {
            self.sys_at = self.now;
            self.sys_light = win::light_mode();
        }
        let goal = T::new(&self.s.look, &self.s.theme, self.sys_light);
        gfx::set_mode(goal.marquee, !self.s.animations);
        if goal != self.goal {
            if goal.marquee != self.goal.marquee {
                self.page_at = self.now;
            }
            self.from = self.t;
            self.goal = goal;
            self.blend_at = self.now;
        }
        let k = ease(since(ctx, self.blend_at, 0.0, 0.4));
        self.t = if k < 1.0 { T::blend(&self.from, &goal, k) } else { goal };
        if self.styled != Some(self.t) {
            self.styled = Some(self.t);
            crate::shell::style(ctx, &self.t);
        }
    }

    fn remember_place(&mut self, ctx: &Context) {
        let (max, r) = ctx.input(|i| (i.viewport().maximized.unwrap_or(false), i.viewport().outer_rect));
        self.prefs.maximized = max;
        if let Some(r) = r.filter(|r| !max && r.width() > 100.0 && r.min.x > -30_000.0) {
            self.prefs.window = Some([r.min.x, r.min.y, r.width(), r.height()]);
        }
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        #[cfg(feature = "tour")]
        if std::env::var("MOODEX_TOUR_X").is_err() {
            ctx.send_viewport_cmd(ViewportCommand::RequestPaintWhileHidden);
        }
        while let Ok(step) = self.steps.try_recv() {
            step(self, ctx);
        }
        self.refresh();
        // The first frame has been drawn, so the window can go to the tray.
        if self.tuck && self.placed {
            self.tuck = false;
            win::hide();
            win::cloak(false);
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.quit && self.s.minimize_to_tray && self.tray.is_some()
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.prefs.save();
            win::hide();
        }
        // Live clocks and slow system changes; nothing else needs a frame while the window rests.
        let live = self.games.values().any(|g| g.running_since.is_some());
        if win::is_shown() {
            ctx.request_repaint_after(Duration::from_millis(if live { 1000 } else { 5000 }));
        }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.now = ctx.input(|i| i.time);
        if ctx.input(|i| i.pointer.delta().length() > 0.0 || !i.events.is_empty()) {
            self.calmed_at = self.now;
        }
        self.looks(&ctx);
        self.pics.pump(&ctx);
        #[cfg(feature = "tour")]
        crate::tour::step(self, &ctx, _frame);
        self.keys(&ctx);
        if !self.placed {
            self.placed = true;
            self.page_at = self.now;
        }
        if self.tuck {
            ctx.request_repaint();
        }
        self.remember_place(&ctx);
        let full: Rect = ctx.content_rect();
        ui.painter().rect_filled(full, 0.0, self.t.bg);
        self.shell(ui, full);
        self.draw_sheets(&ctx, full);
        self.draw_toasts(&ctx, full);
        self.edges(&ctx, full);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save_open_game();
        self.prefs.save();
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        self.t.bg.to_normalized_gamma_f32()
    }

    #[cfg(feature = "tour")]
    fn raw_input_hook(&mut self, _ctx: &Context, raw: &mut egui::RawInput) {
        crate::tour::feed(raw);
    }
}
