// scanner.rs - The game folders against a real disk: installs, removals, the Recycle Bin, reinstalls, drives.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // test code

use camino::{Utf8Path, Utf8PathBuf};
use moodex_core::paths::DetectRegistry;
use moodex_core::{GameDraft, GameFilter, SessionSource, SortOrder};
use moodex_images::ImageCache;
use moodex_library::{ActorCache, Deps, GameView, LibraryHandle, Pace, PlayEvent, ScanEvent, Scanner, ScannerHandle};
use moodex_rawg::{KeySource, RawgClient, RawgConfig};
use moodex_store::Store;
use std::sync::{Arc, RwLock};
use std::time::Duration;
use time::OffsetDateTime;

const NEVER: Duration = Duration::from_secs(3600);

struct Pc {
    _dir: tempfile::TempDir,
    games: Utf8PathBuf,
    away: Utf8PathBuf,
    lib: LibraryHandle,
    scanner: ScannerHandle,
}

impl Pc {
    // No RAWG key, so no test touches the network. The slow check is off unless a test asks for it.
    async fn new(tick: Duration) -> Pc {
        let d = tempfile::tempdir().unwrap();
        let root = Utf8PathBuf::from_path_buf(d.path().to_path_buf()).unwrap();
        let (games, away) = (root.join("Games"), root.join("Away"));
        std::fs::create_dir_all(&games).unwrap();
        std::fs::create_dir_all(&away).unwrap();
        let deps = Deps {
            images: ImageCache::new(root.join("covers"), 1024 * 1024).unwrap(),
            registry: Arc::new(RwLock::new(DetectRegistry::new())),
            backup_dir: None,
        };
        let lib = LibraryHandle::spawn(Store::open_rw(&root.join("moodex.db")).unwrap(), deps).await.unwrap();
        let cache = Arc::new(ActorCache(lib.clone()));
        let rawg = RawgClient::new(RawgConfig::default(), cache, KeySource::None).unwrap();
        let pace = Pace { settle: Duration::from_millis(400), check: Duration::from_millis(200), tick };
        let scanner = Scanner::spawn_paced(lib.clone(), rawg, pace);
        Pc { _dir: d, games, away, lib, scanner }
    }

    async fn watch(&self) {
        self.lib.set_setting("scan_folders".into(), serde_json::json!([self.games])).await.unwrap();
        self.scanner.scan_now().await.unwrap();
    }

    async fn all(&self) -> Vec<GameView> {
        self.lib.list_games(GameFilter::default(), SortOrder::Title).await.unwrap()
    }

    async fn on_pc(&self) -> Vec<String> {
        let f = GameFilter { installed_only: true, ..GameFilter::default() };
        self.lib.list_games(f, SortOrder::Title).await.unwrap().into_iter().map(|g| g.title).collect()
    }

    async fn until_on_pc(&self, want: &[&str]) {
        for _ in 0..150 {
            if self.on_pc().await == want {
                return;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        panic!("on this PC: {:?}, expected {want:?}", self.on_pc().await);
    }
}

fn exe(p: &Utf8Path) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, vec![0u8; 200_000]).unwrap();
}

#[tokio::test]
async fn adding_a_folder_adds_its_games_everywhere() {
    let pc = Pc::new(NEVER).await;
    exe(&pc.games.join("Hades").join("Hades.exe"));
    exe(&pc.games.join("Celeste").join("Celeste.exe"));
    // Saving the setting is enough; nobody presses Scan now.
    pc.lib.set_setting("scan_folders".into(), serde_json::json!([pc.games])).await.unwrap();
    pc.until_on_pc(&["Celeste", "Hades"]).await;
    assert_eq!(pc.all().await.len(), 2);
    exe(&pc.games.join("Tunic").join("Tunic.exe"));
    pc.until_on_pc(&["Celeste", "Hades", "Tunic"]).await;
}

#[tokio::test]
async fn a_deleted_game_leaves_the_pc_list_but_keeps_its_playtime() {
    let pc = Pc::new(NEVER).await;
    exe(&pc.games.join("Hades").join("x64").join("Hades.exe"));
    pc.watch().await;
    let id = pc.all().await[0].id;
    let at = OffsetDateTime::now_utc() - time::Duration::hours(2);
    pc.lib.play_event(PlayEvent::Started { game_id: id, source: SessionSource::JobObject, at }).await.unwrap();
    let at = at + time::Duration::hours(1);
    pc.lib.play_event(PlayEvent::Ended { game_id: id, at }).await.unwrap();
    let minutes = pc.all().await[0].minutes;
    assert!(minutes > 59.0, "{minutes}");

    let mut events = pc.scanner.subscribe();
    std::fs::remove_dir_all(pc.games.join("Hades")).unwrap();
    pc.until_on_pc(&[]).await;
    let v = pc.all().await;
    assert_eq!(v.len(), 1);
    assert!(!v[0].installed && v[0].install_missing && (v[0].minutes - minutes).abs() < 0.01);
    assert_eq!(pc.lib.dashboard().await.unwrap().stats.installed, 0);
    assert_eq!(events.recv().await.unwrap(), ScanEvent::Removed { titles: vec!["Hades".into()] });

    // Installed again: the same entry, not a second one.
    exe(&pc.games.join("Hades").join("x64").join("Hades.exe"));
    pc.until_on_pc(&["Hades"]).await;
    let v = pc.all().await;
    assert!(v.len() == 1 && v[0].id == id && (v[0].minutes - minutes).abs() < 0.01);
}

// The Recycle Bin and same-drive moves report the folder only, never the program inside it.
#[tokio::test]
async fn a_folder_moved_out_and_in_is_noticed() {
    let pc = Pc::new(NEVER).await;
    exe(&pc.games.join("Hades").join("Hades.exe"));
    pc.watch().await;
    std::fs::rename(pc.games.join("Hades"), pc.away.join("Hades")).unwrap();
    pc.until_on_pc(&[]).await;
    std::fs::rename(pc.away.join("Hades"), pc.games.join("Hades")).unwrap();
    pc.until_on_pc(&["Hades"]).await;
    exe(&pc.away.join("Tunic").join("Tunic.exe"));
    std::fs::rename(pc.away.join("Tunic"), pc.games.join("Tunic")).unwrap();
    pc.until_on_pc(&["Hades", "Tunic"]).await;
    assert_eq!(pc.all().await.len(), 2);
}

#[tokio::test]
async fn leftover_tools_do_not_pass_for_the_game_but_a_reinstall_does() {
    let pc = Pc::new(NEVER).await;
    let dir = pc.games.join("Hades");
    exe(&dir.join("Hades.exe"));
    pc.watch().await;
    exe(&dir.join("ModManager.exe"));
    std::fs::remove_file(dir.join("Hades.exe")).unwrap();
    pc.until_on_pc(&[]).await;
    pc.scanner.scan_now().await.unwrap();
    assert!(pc.on_pc().await.is_empty());
    exe(&dir.join("bin").join("Hades-Win64-Shipping.exe"));
    pc.until_on_pc(&["Hades"]).await;
    assert_eq!(pc.all().await.len(), 1);
}

#[tokio::test]
async fn an_install_joins_the_library_game_of_that_name() {
    let pc = Pc::new(NEVER).await;
    let id = pc.lib.add_game(GameDraft { title: "Hades".into(), ..GameDraft::default() }).await.unwrap();
    exe(&pc.games.join("Hades").join("Hades.exe"));
    pc.watch().await;
    let v = pc.all().await;
    assert!(v.len() == 1 && v[0].id == id && v[0].installed);
}

// A drive that is unplugged takes its games off the list and brings them back.
#[tokio::test]
async fn games_follow_their_drive() {
    let pc = Pc::new(Duration::from_millis(300)).await;
    exe(&pc.games.join("Hades").join("Hades.exe"));
    pc.watch().await;
    std::fs::rename(&pc.games, pc.away.join("Drive")).unwrap();
    pc.until_on_pc(&[]).await;
    tokio::time::sleep(Duration::from_millis(700)).await;
    exe(&pc.away.join("Drive").join("Tunic").join("Tunic.exe"));
    std::fs::rename(pc.away.join("Drive"), &pc.games).unwrap();
    pc.until_on_pc(&["Hades", "Tunic"]).await;
    // And the folder is watched again.
    std::fs::remove_dir_all(pc.games.join("Hades")).unwrap();
    pc.until_on_pc(&["Tunic"]).await;
    assert_eq!(pc.all().await.len(), 2);
}
