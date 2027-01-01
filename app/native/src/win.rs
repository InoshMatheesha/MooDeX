// win.rs - Windows pieces: tray icon and menu, start with Windows, the light/dark setting, showing the window.

use crate::engine::Engine;
use crate::tray_icons::{self, Source};
use moodex_core::{ContentHash, GameFilter, GameId, SortOrder};
use moodex_images::Variant;
use moodex_library::GameView;
use moodex_winproc::WindowRef;
use std::collections::HashMap;
use std::str::FromStr;
use std::sync::OnceLock;
use tray_icon::menu::{
    Icon as MenuIcon, IconMenuItem, IsMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu,
};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

const PLAY: &str = "play:";
const RECENT_MAX: usize = 6;
const ALL_MAX: usize = 40;
const TITLE_MAX: usize = 42;
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_NAME: &str = "MooDeX";

static WINDOW: OnceLock<WindowRef> = OnceLock::new();

// Remember the main window so any thread can bring it up.
pub fn set_window(frame: &impl raw_window_handle::HasWindowHandle) {
    let Ok(h) = frame.window_handle() else { return };
    if let raw_window_handle::RawWindowHandle::Win32(h) = h.as_raw() {
        let w = WindowRef::from_raw(h.hwnd.get());
        w.round_corners();
        if !w.follow_screens() {
            tracing::warn!("the window cannot follow screens with another scale");
        }
        let _ = WINDOW.set(w);
    }
}

pub fn show() {
    if let Some(w) = WINDOW.get() {
        w.show();
    }
}

pub fn hide() {
    if let Some(w) = WINDOW.get() {
        w.hide();
    }
}

// Keep the window off the screen, even while it counts as shown.
pub fn cloak(on: bool) {
    if let Some(w) = WINDOW.get() {
        w.cloak(on);
    }
}

pub fn is_shown() -> bool {
    WINDOW.get().is_none_or(|w| w.is_shown())
}

// Whether Windows apps are set to light.
pub fn light_mode() -> bool {
    windows_registry::CURRENT_USER
        .open(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .and_then(|k| k.get_u32("AppsUseLightTheme"))
        .is_ok_and(|v| v == 1)
}

// The same entry the earlier app uses, so there is only ever one. Written only when the user flips the switch.
pub fn set_autostart(on: bool) {
    let done = (|| -> anyhow::Result<()> {
        let k = windows_registry::CURRENT_USER.create(RUN_KEY)?;
        if on {
            k.set_string(RUN_NAME, format!("\"{}\" --minimized", std::env::current_exe()?.display()))?;
        } else if k.get_string(RUN_NAME).is_ok() {
            k.remove_value(RUN_NAME)?;
        }
        Ok(())
    })();
    if let Err(e) = done {
        tracing::warn!(error = %e, "could not change the start-with-Windows entry");
    }
}

pub fn window_icon() -> Option<egui::IconData> {
    let img = image::load_from_memory(include_bytes!("../assets/img/icon.png")).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData { rgba: img.into_raw(), width, height })
}

// ---------- tray ----------

pub struct Tray {
    icon: TrayIcon,
}

impl Tray {
    pub fn new(eng: &Engine) -> Option<Tray> {
        let i = window_icon()?;
        let icon = Icon::from_rgba(i.rgba, i.width, i.height).ok()?;
        let tray = TrayIconBuilder::new()
            .with_tooltip("MooDeX")
            .with_menu(Box::new(build(&[], &[], 0)))
            .with_menu_on_left_click(false)
            .with_icon(icon)
            .build()
            .map_err(|e| tracing::warn!(error = %e, "tray icon unavailable"))
            .ok()?;
        let e = eng.clone();
        MenuEvent::set_event_handler(Some(move |ev: MenuEvent| on_menu(&e, ev.id.as_ref())));
        let e = eng.clone();
        TrayIconEvent::set_event_handler(Some(move |ev: TrayIconEvent| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = ev {
                show();
                e.post(|_, _| ());
            }
        }));
        Some(Tray { icon: tray })
    }

    pub fn update(&self, m: TrayMenu) {
        self.icon.set_menu(Some(Box::new(build(&m.recent, &m.all, m.total))));
        let playing: Vec<&str> = m.all.iter().filter(|e| e.running).map(|e| e.title.as_str()).collect();
        let tip = if playing.is_empty() { "MooDeX".into() } else { format!("MooDeX - playing {}", playing.join(", ")) };
        if let Err(e) = self.icon.set_tooltip(Some(tip)) {
            tracing::debug!(error = %e, "tray tooltip");
        }
    }
}

fn on_menu(eng: &Engine, id: &str) {
    match id {
        "show" | "more" => {
            show();
            eng.post(|_, _| ());
        }
        "quit" => {
            // The window has to be up for its last frame, which closes it.
            eng.post(|a, c| a.quit(c));
            show();
        }
        _ => {
            let Some(game) = id.strip_prefix(PLAY).and_then(|s| GameId::from_str(s).ok()) else { return };
            let player = eng.player.clone();
            eng.run(async move { player.play(game).await }, |a, _, r| {
                if let Err(e) = r {
                    show();
                    a.toast_bad(e.to_string());
                }
            });
        }
    }
}

pub struct Entry {
    id: GameId,
    title: String,
    running: bool,
    icon: Vec<u8>,
}

pub struct TrayMenu {
    recent: Vec<Entry>,
    all: Vec<Entry>,
    total: usize,
}

// '&' would underline the next letter, and very long titles would widen the menu.
fn short(title: &str) -> String {
    let mut t: String = title.chars().take(TITLE_MAX).collect();
    if title.chars().count() > TITLE_MAX {
        t = format!("{}...", t.trim_end());
    }
    t.replace('&', "&&")
}

fn game_item(e: &Entry) -> IconMenuItem {
    let text = if e.running { format!("{}  -  playing", short(&e.title)) } else { short(&e.title) };
    let icon = MenuIcon::from_rgba(e.icon.clone(), tray_icons::SIZE, tray_icons::SIZE).ok();
    IconMenuItem::with_id(format!("{PLAY}{}", e.id), text, !e.running, icon, None)
}

fn build(recent: &[Entry], all: &[Entry], total: usize) -> Menu {
    let menu = Menu::new();
    let add = |i: &dyn IsMenuItem| {
        if let Err(e) = menu.append(i) {
            tracing::debug!(error = %e, "tray menu item");
        }
    };
    if all.is_empty() {
        add(&MenuItem::with_id("none", "No installed games yet", false, None));
    } else {
        if !recent.is_empty() {
            add(&MenuItem::with_id("recent", "Recent games", false, None));
            recent.iter().for_each(|e| add(&game_item(e)));
            add(&PredefinedMenuItem::separator());
        }
        let sub = Submenu::with_id("all", format!("Installed games ({total})"), true);
        for e in all {
            let _ = sub.append(&game_item(e));
        }
        if total > all.len() {
            let _ = sub.append(&PredefinedMenuItem::separator());
            let _ = sub.append(&MenuItem::with_id("more", "More in MooDeX...", true, None));
        }
        add(&sub);
    }
    add(&PredefinedMenuItem::separator());
    add(&MenuItem::with_id("show", "Show MooDeX", true, None));
    add(&MenuItem::with_id("quit", "Quit MooDeX", true, None));
    menu
}

async fn source(eng: &Engine, g: &GameView) -> Source {
    let exe = g.install.as_ref().and_then(|i| i.effective_detect().cloned()).filter(|p| p.exists());
    let key = format!("{}|{}|{}", g.id, exe.as_ref().map_or("", |p| p.as_str()), g.cover_key.as_deref().unwrap_or(""));
    let mut cover = None;
    if exe.is_none() && !tray_icons::is_cached(&key) {
        if let Some(k) = &g.cover_key {
            // Only covers already on this PC; the tray never causes a download.
            if eng.images.is_cached(&ContentHash(k.clone())) {
                cover = eng.images.load(k, Variant::Thumb).await.ok().map(|b| b.to_vec());
            }
        }
    }
    Source { key, title: g.title.clone(), exe, cover }
}

// Collect the installed games and draw their small icons, away from the window.
pub async fn tray_menu(eng: Engine) -> Option<TrayMenu> {
    let filter = GameFilter { installed_only: true, ..GameFilter::default() };
    let installed = eng.library.list_games(filter, SortOrder::Title).await.ok()?;
    let mut recent: Vec<&GameView> = installed.iter().filter(|g| g.last_played.is_some()).collect();
    recent.sort_by_key(|g| std::cmp::Reverse(g.last_played.as_deref().and_then(crate::words::parse)));
    recent.truncate(RECENT_MAX);
    let mut wanted: Vec<(GameId, bool, Source)> = vec![];
    for g in installed.iter().take(ALL_MAX).chain(recent.iter().copied()) {
        if !wanted.iter().any(|w| w.0 == g.id) {
            wanted.push((g.id, g.running_since.is_some(), source(&eng, g).await));
        }
    }
    let icons: HashMap<GameId, Vec<u8>> = tokio::task::spawn_blocking(move || {
        wanted.iter().map(|(id, live, s)| (*id, tray_icons::render(s, *live))).collect()
    })
    .await
    .ok()?;
    let entry = |g: &GameView| Entry {
        id: g.id,
        title: g.title.clone(),
        running: g.running_since.is_some(),
        icon: icons.get(&g.id).cloned().unwrap_or_default(),
    };
    Some(TrayMenu {
        recent: recent.iter().map(|g| entry(g)).collect(),
        all: installed.iter().take(ALL_MAX).map(entry).collect(),
        total: installed.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_titles_are_safe_and_short() {
        assert_eq!(short("Ratchet & Clank"), "Ratchet && Clank");
        assert!(short(&"x".repeat(80)).ends_with("..."));
    }
}
