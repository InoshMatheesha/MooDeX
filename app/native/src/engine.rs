// engine.rs - The link between the window and MooDeX's engine: everything slow runs on background threads,
// and each result comes back as a small step applied before the next frame.

use crate::app::App;
use crate::error::{ApiError, ApiResult};
use crate::keys;
use crate::paths::AppDirs;
use anyhow::{Context as _, Result};
use camino::Utf8PathBuf;
use moodex_core::matching::rank_matches;
use moodex_core::paths::DetectRegistry;
use moodex_core::text::title_from_exe_path;
use moodex_core::{GameDraft, GameId, Install, LaunchTarget, RawgGame, Status};
use moodex_images::ImageCache;
use moodex_library::{
    game_folder_for, ActorCache, Deps, ExportDoc, ImportReport, Installed, LibraryHandle, PlayTracker, Player, Scanner,
    ScannerHandle, Settings, TrackerHandle,
};
use moodex_rawg::{Page, RawgClient, RawgConfig};
use moodex_store::Store;
use std::collections::HashMap;
use std::future::Future;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, OnceLock, RwLock};
use std::time::Duration;
use tokio::runtime::Handle;
use tokio::sync::mpsc;

pub type Step = Box<dyn FnOnce(&mut App, &egui::Context) + Send>;

#[derive(Clone)]
pub struct Engine {
    pub library: LibraryHandle,
    pub player: Player,
    pub scanner: ScannerHandle,
    pub tracker: TrackerHandle,
    pub rawg: RawgClient,
    pub images: ImageCache,
    pub dirs: AppDirs,
    pub rt: Handle,
    tx: Sender<Step>,
    pub ctx: Arc<OnceLock<egui::Context>>,
}

impl Engine {
    pub async fn start(dirs: AppDirs) -> Result<(Self, Receiver<Step>, Settings)> {
        let store = Store::open_rw(&dirs.db).context("opening the library database")?;
        let settings = Settings::from_stored(&store.settings().context("reading settings")?);
        let images = ImageCache::new(dirs.covers.clone(), settings.image_cache_budget_mb * 1024 * 1024)
            .map_err(|e| anyhow::anyhow!("image cache: {e}"))?;
        let registry = Arc::new(RwLock::new(DetectRegistry::new()));
        let deps =
            Deps { images: images.clone(), registry: Arc::clone(&registry), backup_dir: Some(dirs.backups.clone()) };
        let library = LibraryHandle::spawn(store, deps).await.map_err(|e| anyhow::anyhow!("library: {e}"))?;
        let rawg =
            RawgClient::new(RawgConfig::default(), Arc::new(ActorCache(library.clone())), keys::key_source(&settings))
                .map_err(|e| anyhow::anyhow!("rawg client: {e}"))?;

        // Windows' process events can take seconds to come up; start-up never waits for them.
        let (fwd_tx, fwd_rx) = mpsc::channel(256);
        let reg = Arc::clone(&registry);
        tokio::task::spawn_blocking(move || match moodex_winproc::watch_processes(reg) {
            Ok(mut rx) => {
                tokio::spawn(async move {
                    while let Some(ev) = rx.recv().await {
                        if fwd_tx.send(ev).await.is_err() {
                            break;
                        }
                    }
                });
            }
            Err(e) => tracing::error!(error = %e, "process watcher could not start; only launched games are tracked"),
        });
        let stub = Duration::from_secs(settings.stub_threshold_seconds);
        let tracker = PlayTracker::spawn(library.clone(), registry, Some(fwd_rx), stub);
        let player = Player::new(library.clone(), tracker.clone());
        let scanner = Scanner::spawn(library.clone(), rawg.clone());
        let (tx, rx) = channel();
        let eng = Self {
            library,
            player,
            scanner,
            tracker,
            rawg,
            images,
            dirs,
            rt: Handle::current(),
            tx,
            ctx: Arc::new(OnceLock::new()),
        };
        eng.forward_events();
        Ok((eng, rx, settings))
    }

    // Queue a step for the window and wake it.
    pub fn post(&self, step: impl FnOnce(&mut App, &egui::Context) + Send + 'static) {
        if self.tx.send(Box::new(step)).is_ok() {
            if let Some(c) = self.ctx.get() {
                c.request_repaint();
            }
        }
    }

    // Do `work` in the background, then `then` with its result in the window.
    pub fn run<R: Send + 'static>(
        &self,
        work: impl Future<Output = R> + Send + 'static,
        then: impl FnOnce(&mut App, &egui::Context, R) + Send + 'static,
    ) -> tokio::task::AbortHandle {
        let me = self.clone();
        self.rt
            .spawn(async move {
                let r = work.await;
                me.post(move |a, c| then(a, c, r));
            })
            .abort_handle()
    }

    fn forward_events(&self) {
        use tokio::sync::broadcast::error::RecvError;
        let mut rx = self.library.subscribe();
        let me = self.clone();
        tokio::spawn(async move {
            loop {
                match rx.recv().await {
                    Ok(ev) => me.post(move |a, _| a.on_library(ev)),
                    Err(RecvError::Lagged(_)) => me.post(|a, _| a.reload_all()),
                    Err(RecvError::Closed) => break,
                }
            }
        });
        let mut scans = self.scanner.subscribe();
        let me = self.clone();
        tokio::spawn(async move {
            loop {
                match scans.recv().await {
                    Ok(ev) => me.post(move |a, _| a.on_scan(ev)),
                    Err(RecvError::Lagged(_)) => {}
                    Err(RecvError::Closed) => break,
                }
            }
        });
        let mut updates = self.rawg.subscribe_updates();
        let me = self.clone();
        tokio::spawn(async move {
            loop {
                match updates.recv().await {
                    Ok(_) => me.post(|a, _| a.discover_refreshed()),
                    Err(RecvError::Lagged(_)) => {}
                    Err(RecvError::Closed) => break,
                }
            }
        });
    }

    // ---------- Discover ----------

    pub async fn decorate(&self, page: Page<RawgGame>) -> ApiResult<Found> {
        let owned: HashMap<i64, GameId> = self.library.rawg_ids().await?.into_iter().collect();
        let list = page
            .results
            .into_iter()
            .map(|g| Find {
                cover: g.background_image.as_deref().map(|u| self.images.register(u).0),
                owned: owned.get(&g.id).copied(),
                game: g,
            })
            .collect();
        Ok(Found { list, more: page.has_next })
    }

    pub async fn search(&self, query: &str, page: u32) -> ApiResult<Found> {
        let q: String = query.chars().take(200).collect();
        let p = self.rawg.search(&q, page).await?;
        self.decorate(p).await
    }

    // Guess a title from an exe (or take the typed one), then rank RAWG results against it.
    pub async fn match_title(&self, path: Option<String>, query: Option<String>) -> ApiResult<(String, Vec<Find>)> {
        let title = match (query.filter(|q| !q.trim().is_empty()), path) {
            (Some(q), _) => q.trim().to_string(),
            (None, Some(p)) => title_from_exe_path(&Utf8PathBuf::from(p)),
            (None, None) => return Err(ApiError::new("invalid", "nothing to match")),
        };
        let page = self.rawg.search(&title, 1).await?;
        let ranked = rank_matches(&title, &page.results).into_iter().take(8).map(|s| s.item).collect();
        let d = self.decorate(Page { results: ranked, has_next: false, count: 0 }).await?;
        Ok((title, d.list))
    }

    pub async fn add_found(&self, g: RawgGame, status: Status) -> ApiResult<GameId> {
        Ok(self.library.add_game(draft_from_rawg(&g, status)).await?)
    }

    pub async fn add_pc_game(&self, path: String, title: String, game: Option<RawgGame>) -> ApiResult<Installed> {
        let launch = LaunchTarget::Exe { path: path.into(), args: vec![], working_dir: None };
        let mut draft = match &game {
            Some(g) => draft_from_rawg(g, Status::Playing),
            None => GameDraft { title, status: Status::Playing, ..GameDraft::default() },
        };
        draft.install = Some(Install { launch, detect_exe: None });
        Ok(self.library.add_installed(draft).await?)
    }

    // ---------- library ----------

    pub async fn delete_game(&self, id: GameId) -> ApiResult<()> {
        let path = self.library.get_raw(id).await?.and_then(|g| g.install).and_then(|i| match i.launch {
            LaunchTarget::Exe { path, .. } | LaunchTarget::Shortcut { path } => Some(path),
            LaunchTarget::Uri { .. } => i.detect_exe,
        });
        self.library.delete_game(id).await?;
        // A deleted auto-detected game must not come back on the next scan.
        if let Some(path) = path {
            let s = self.library.settings().await?;
            if let Some(folder) = game_folder_for(&path, &s.scan_folders) {
                let mut ignored = s.scan_ignored.clone();
                ignored.push(folder.to_string());
                self.library.set_setting("scan_ignored".into(), serde_json::json!(ignored)).await?;
            }
        }
        Ok(())
    }

    pub async fn set_setting(&self, key: &str, value: serde_json::Value) -> ApiResult<Settings> {
        let s = self.library.set_setting(key.into(), value).await?;
        match key {
            "launch_at_startup" => crate::win::set_autostart(s.launch_at_startup),
            "rawg_key_source" | "rawg_proxy_url" => self.rawg.set_source(keys::key_source(&s)),
            "stub_threshold_seconds" => {
                self.tracker.set_stub_threshold(Duration::from_secs(s.stub_threshold_seconds)).await;
            }
            _ => {}
        }
        Ok(s)
    }

    // Store or clear the personal key in Windows Credential Manager.
    pub async fn set_rawg_key(&self, key: Option<String>) -> ApiResult<Settings> {
        keys::set_user_key(key.as_deref()).map_err(|e| ApiError::new("credential", e))?;
        let mut s = self.library.settings().await?;
        if key.as_deref().is_some_and(|k| !k.trim().is_empty()) && s.rawg_key_source != "user" {
            s = self.library.set_setting("rawg_key_source".into(), serde_json::json!("user")).await?;
        }
        self.rawg.set_source(keys::key_source(&s));
        Ok(s)
    }

    // ---------- files ----------

    pub async fn export(&self, dest: Utf8PathBuf) -> ApiResult<usize> {
        let doc = self.library.export_doc().await?;
        let n = doc.games.len();
        let bytes = serde_json::to_vec_pretty(&doc).map_err(|e| ApiError::new("error", e.to_string()))?;
        tokio::task::spawn_blocking(move || moodex_store::write_atomic(&dest, &bytes))
            .await
            .map_err(|e| ApiError::new("error", e.to_string()))?
            .map_err(|e| ApiError::new("io", e.to_string()))?;
        Ok(n)
    }

    pub async fn import(&self, path: Utf8PathBuf) -> ApiResult<ImportReport> {
        let text = tokio::fs::read_to_string(&path).await.map_err(|e| ApiError::new("io", e.to_string()))?;
        let doc: ExportDoc =
            serde_json::from_str(&text).map_err(|e| ApiError::new("import", format!("not a MooDeX export: {e}")))?;
        Ok(self.library.import_doc(doc).await?)
    }
}

// A game found on RAWG, with its cover key and whether the library already has it.
#[derive(Debug, Clone)]
pub struct Find {
    pub game: RawgGame,
    pub cover: Option<String>,
    pub owned: Option<GameId>,
}

pub struct Found {
    pub list: Vec<Find>,
    pub more: bool,
}

pub fn draft_from_rawg(g: &RawgGame, status: Status) -> GameDraft {
    GameDraft {
        title: g.name.clone(),
        rawg_id: Some(g.id),
        cover_url: g.background_image.clone(),
        release_date: release(g.released.as_deref()),
        status,
        genres: g.genres.clone(),
        ..GameDraft::default()
    }
}

pub fn release(d: Option<&str>) -> Option<time::Date> {
    let fmt = time::macros::format_description!("[year]-[month]-[day]");
    d.and_then(|d| time::Date::parse(d, &fmt).ok())
}

// A file or folder chooser that never blocks the window.
pub async fn pick(title: &str, name: &str, ext: &[&str]) -> Option<Utf8PathBuf> {
    let f = rfd::AsyncFileDialog::new().set_title(title).add_filter(name, ext).pick_file().await?;
    Utf8PathBuf::from_path_buf(f.path().to_path_buf()).ok()
}

pub async fn pick_folder(title: &str) -> Option<Utf8PathBuf> {
    let f = rfd::AsyncFileDialog::new().set_title(title).pick_folder().await?;
    Utf8PathBuf::from_path_buf(f.path().to_path_buf()).ok()
}

pub async fn pick_save(title: &str, file: &str) -> Option<Utf8PathBuf> {
    let d = rfd::AsyncFileDialog::new().set_title(title).set_file_name(file).add_filter("MooDeX export", &["json"]);
    Utf8PathBuf::from_path_buf(d.save_file().await?.path().to_path_buf()).ok()
}
