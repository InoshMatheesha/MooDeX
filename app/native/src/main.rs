// main.rs - MooDeX drawn natively in Rust: the same engine as before, without a browser inside.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")] // no console window in release

mod add_sheet;
mod app;
mod dash;
mod dash_original;
mod discover;
mod engine;
// Shared with the earlier app, which uses a few parts this one does not.
#[allow(dead_code)]
#[path = "../../src-tauri/src/error.rs"]
mod error;
mod game_sheet;
mod gfx;
mod icons;
#[path = "../../src-tauri/src/keys.rs"]
mod keys;
mod kit;
mod library;
#[allow(dead_code)]
#[path = "../../src-tauri/src/logging.rs"]
mod logging;
#[path = "../../src-tauri/src/paths.rs"]
mod paths;
mod pics;
mod prefs;
mod search;
mod settings;
mod sheets;
mod shell;
mod theme;
#[cfg(feature = "tour")]
mod tour;
#[allow(dead_code)]
#[path = "../../src-tauri/src/tray_icons.rs"]
mod tray_icons;
mod updates;
mod win;
mod words;

use crate::engine::Engine;
use crate::paths::AppDirs;
use egui::{pos2, vec2, ViewportBuilder};
use moodex_winproc::Claim;

const EVENT: &str = "MooDeX-native-show";
// The name the earlier app's single-copy check holds; the two must not track one library together.
const EARLIER: &str = "io.moodex.app-sim";

// Exported as 0, this tells RivaTuner Statistics Server (MSI Afterburner) not to draw its overlay on MooDeX.
// Not the environment variable of the same name: games started from here would inherit it and lose theirs.
#[allow(unsafe_code)] // only for the fixed name; nothing else in the program uses it
#[no_mangle]
#[used]
#[allow(non_upper_case_globals)]
pub static RTSSHooksCompatibility: u32 = 0;

fn main() {
    #[cfg(feature = "tour")]
    if !tour::allowed() {
        return complain("The tour build only runs on its own data folder.");
    }
    let dirs = match AppDirs::resolve() {
        Ok(d) => d,
        Err(e) => return complain(&format!("MooDeX cannot create its data folder: {e:#}")),
    };
    let _log = logging::init_logging(&dirs.logs).ok();
    tracing::info!(version = env!("CARGO_PKG_VERSION"), build = env!("MOODEX_BUILD_HASH"), data = %dirs.root, "MooDeX (native) starting");
    // The test tour runs on its own data folder, so it never competes with a real copy.
    if !cfg!(feature = "tour") {
        match moodex_winproc::claim_single_copy(EVENT, EARLIER, win::show) {
            Claim::First => {}
            Claim::Asked => return,
            Claim::OtherApp => {
                return complain(
                    "MooDeX is already running.\n\nQuit it from its tray icon first, then open this version. \
                     Only one can record your playtime at a time.",
                )
            }
        }
    }
    moodex_winproc::set_app_id("io.moodex.app");
    if let Err(e) = run(dirs) {
        tracing::error!(error = %format!("{e:#}"), "MooDeX failed");
        complain(&format!("MooDeX could not start: {e:#}"));
    }
}

fn complain(what: &str) {
    rfd::MessageDialog::new().set_title("MooDeX").set_description(what).set_level(rfd::MessageLevel::Info).show();
}

fn run(dirs: AppDirs) -> anyhow::Result<()> {
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(4).enable_all().build()?;
    let (eng, steps, settings) = rt.block_on(Engine::start(dirs))?;
    let prefs = prefs::Prefs::load(&eng.dirs.root);
    let quiet = settings.start_minimized && std::env::args().any(|a| a == "--minimized");

    let mut v = ViewportBuilder::default()
        .with_title("MooDeX")
        .with_app_id("io.moodex.app")
        .with_decorations(false)
        .with_inner_size(vec2(1340.0, 820.0))
        .with_min_inner_size(vec2(960.0, 620.0))
        // Started with Windows, the window must not take the keyboard either.
        .with_active(!quiet);
    if let Some(i) = win::window_icon() {
        v = v.with_icon(i);
    }
    let place = prefs.window.filter(|w| w[2] >= 900.0 && w[3] >= 560.0);
    if let Some([x, y, w, h]) = place {
        v = v.with_inner_size(vec2(w, h)).with_position(pos2(x, y)).with_maximized(prefs.maximized);
    }
    #[cfg(feature = "tour")]
    {
        v = tour::window(v);
    }
    let centered = place.is_none() && !cfg!(feature = "tour");
    let opt = eframe::NativeOptions { viewport: v, centered, multisampling: 0, ..Default::default() };
    let library = eng.library.clone();
    let shown = eframe::run_native(
        "MooDeX",
        opt,
        Box::new(move |cc| Ok(Box::new(app::App::new(cc, eng, steps, settings, prefs, quiet)))),
    );
    // Close live play sessions cleanly so the next start needs no recovery.
    if let Err(e) = rt.block_on(library.shutdown()) {
        tracing::warn!(error = %e, "library shutdown");
    }
    rt.shutdown_timeout(std::time::Duration::from_secs(2));
    tracing::info!("MooDeX exited");
    shown.map_err(|e| anyhow::anyhow!("{e}"))
}
