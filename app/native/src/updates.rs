// updates.rs - Asks GitHub for a newer MooDeX, downloads it, checks its signature and starts its installer.

use crate::app::{App, Tone};
use crate::error::{ApiError, ApiResult};
use base64::Engine as _;
use minisign_verify::{PublicKey, Signature};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

const FEED: &str = "https://github.com/InoshMatheesha/MooDeX/releases/latest/download/latest.json";
const HOME: &str = "https://github.com/InoshMatheesha/MooDeX/releases/download/";
// The installer settings also hold the public key every update must be signed for.
const CONF: &str = include_str!("../../src-tauri/tauri.conf.json");
const MOST: u64 = 300 * 1024 * 1024;

#[derive(Debug, Clone, Deserialize)]
pub struct Package {
    signature: String,
    url: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Release {
    pub version: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    platforms: HashMap<String, Package>,
}

impl Release {
    // The notes without their Markdown marks.
    pub fn plain_notes(&self) -> String {
        let line = |l: &str| {
            let l = l.trim().trim_start_matches('#').trim_start().replace("**", "").replace('`', "");
            l.strip_prefix("- ").map_or(l.clone(), |x| format!("\u{2022} {x}"))
        };
        self.notes.trim().lines().map(line).collect::<Vec<_>>().join("\n")
    }

    // The installer this app can start by itself, if the release has one.
    pub fn package(&self) -> Option<&Package> {
        ["windows-x86_64-nsis", "windows-x86_64"]
            .iter()
            .find_map(|k| self.platforms.get(*k))
            .filter(|p| p.url.starts_with(HOME) && p.url.ends_with("-setup.exe"))
    }
}

// Bytes so far and in all, shared between the download and the window.
#[derive(Default)]
pub struct Got {
    now: AtomicU64,
    all: AtomicU64,
}

impl Got {
    // 0 to 1, or None while the size is unknown.
    pub fn part(&self) -> Option<f32> {
        let all = self.all.load(Ordering::Relaxed);
        (all > 0).then(|| (self.now.load(Ordering::Relaxed) as f32 / all as f32).min(1.0))
    }

    pub fn words(&self) -> String {
        let mb = |x: &AtomicU64| x.load(Ordering::Relaxed) as f64 / 1_048_576.0;
        match self.part() {
            Some(p) if p >= 1.0 => "Checking the download...".into(),
            Some(_) => format!("Downloading, {:.1} of {:.1} MB", mb(&self.now), mb(&self.all)),
            None => "Downloading...".into(),
        }
    }
}

#[derive(Default)]
pub struct Updates {
    pub busy: bool,
    pub found: Option<Release>,
    pub note: String,
    // The last thing tried went wrong.
    pub bad: bool,
    pub got: Option<Arc<Got>>,
}

// Whether `new` is a later version than `now`; anything unreadable never counts as newer.
pub fn newer(new: &str, now: &str) -> bool {
    let parts = |v: &str| -> Option<Vec<u64>> {
        v.trim().trim_start_matches('v').split(['-', '+']).next()?.split('.').map(|x| x.parse().ok()).collect()
    };
    matches!((parts(new), parts(now)), (Some(a), Some(b)) if a > b)
}

fn offline(_: reqwest::Error) -> ApiError {
    ApiError::new("update", "Could not reach GitHub. Check your internet connection.")
}

fn answered(r: &reqwest::Response) -> ApiResult<()> {
    if r.status().is_success() {
        return Ok(());
    }
    Err(ApiError::new("update", format!("GitHub answered with an error ({}).", r.status().as_u16())))
}

async fn ask() -> ApiResult<Release> {
    let c = reqwest::Client::builder().timeout(Duration::from_secs(20)).build().map_err(offline)?;
    let r = c.get(FEED).header("User-Agent", "MooDeX").send().await.map_err(offline)?;
    answered(&r)?;
    let text = r.text().await.map_err(offline)?;
    serde_json::from_str(&text).map_err(|_| ApiError::new("update", "The release information could not be read."))
}

fn our_key() -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(CONF).ok()?;
    Some(v.pointer("/plugins/updater/pubkey")?.as_str()?.to_string())
}

// True only for exactly these bytes, signed with the key's private half, for exactly this version.
fn genuine(data: &[u8], signature: &str, key: &str, version: &str) -> bool {
    let plain = |s: &str| {
        let v = base64::engine::general_purpose::STANDARD.decode(s.trim()).ok()?;
        String::from_utf8(v).ok()
    };
    let check = || {
        let key = PublicKey::decode(&plain(key)?).ok()?;
        let sig = Signature::decode(&plain(signature)?).ok()?;
        key.verify(data, &sig, false).ok()?;
        // Signed along with the file, so an older installer cannot pose as a new version.
        sig.trusted_comment().split('\t').find_map(|x| x.strip_prefix("version:")).map(str::to_string)
    };
    check().is_some_and(|v| v.trim_start_matches('v') == version.trim_start_matches('v'))
}

// The verified installer on disk, in a new folder of its own.
async fn fetch(r: Release, got: Arc<Got>) -> ApiResult<PathBuf> {
    let p = r.package().ok_or_else(|| ApiError::new("update", "This release has no installer for this PC."))?;
    let c = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .read_timeout(Duration::from_secs(30))
        .build()
        .map_err(offline)?;
    let mut a = c.get(&p.url).header("User-Agent", "MooDeX").send().await.map_err(offline)?;
    answered(&a)?;
    got.all.store(a.content_length().unwrap_or(0), Ordering::Relaxed);
    let signature = p.signature.clone();
    let mut data = Vec::new();
    while let Some(part) = a.chunk().await.map_err(offline)? {
        data.extend_from_slice(&part);
        got.now.store(data.len() as u64, Ordering::Relaxed);
        if data.len() as u64 > MOST {
            return Err(ApiError::new("update", "The download is far too large, so it was stopped."));
        }
    }
    let save = move || {
        if !our_key().is_some_and(|k| genuine(&data, &signature, &k, &r.version)) {
            return Err(ApiError::new(
                "update",
                "The download did not pass its safety check, so it was not installed.",
            ));
        }
        let failed = |e: std::io::Error| ApiError::new("update", format!("The download could not be saved: {e}"));
        let dir = tempfile::Builder::new().prefix("MooDeX-update-").tempdir().map_err(failed)?.keep();
        let file = dir.join("MooDeX-setup.exe");
        std::fs::write(&file, &data).map_err(failed)?;
        Ok(file)
    };
    tokio::task::spawn_blocking(save).await.map_err(|e| ApiError::new("update", e.to_string()))?
}

impl App {
    // Quiet at start-up: speaks only when something new exists.
    pub fn startup_update_check(&mut self) {
        if cfg!(feature = "tour") || !self.s.auto_update_check {
            return;
        }
        let work = async {
            tokio::time::sleep(Duration::from_secs(12)).await;
            ask().await
        };
        self.eng.run(work, |a, _, r| match r {
            Ok(r) if newer(&r.version, env!("CARGO_PKG_VERSION")) => {
                if a.updates.busy {
                    return;
                }
                a.toast(format!("MooDeX {} is available. See Settings, Updates.", r.version), Tone::Info);
                a.updates.found = Some(r);
            }
            Ok(_) => tracing::info!("MooDeX is up to date"),
            Err(e) => tracing::info!(error = %e.message, "update check skipped"),
        });
    }

    pub fn check_updates(&mut self) {
        self.updates = Updates { busy: true, note: "Asking GitHub for a new release...".into(), ..Updates::default() };
        self.eng.run(ask(), |a, _, r| {
            let u = &mut a.updates;
            u.busy = false;
            match r {
                Ok(r) if newer(&r.version, env!("CARGO_PKG_VERSION")) => {
                    u.note = format!("MooDeX {} is available. You have {}.", r.version, env!("CARGO_PKG_VERSION"));
                    u.found = Some(r);
                }
                Ok(_) => u.note = format!("You're up to date (MooDeX {}).", env!("CARGO_PKG_VERSION")),
                Err(e) => (u.note, u.bad) = (e.message, true),
            }
        });
    }

    // Download, check, and hand over to the installer. MooDeX closes only once the installer has started,
    // so answering No to Windows' question leaves everything as it was.
    pub fn install_update(&mut self) {
        let Some(r) = self.updates.found.clone().filter(|_| !self.updates.busy) else { return };
        let got = Arc::new(Got::default());
        let u = &mut self.updates;
        (u.busy, u.bad, u.got) = (true, false, Some(Arc::clone(&got)));
        u.note.clear();
        tracing::info!(version = %r.version, "downloading update");
        let eng = self.eng.clone();
        let work = async move {
            let file = fetch(r, got).await?;
            tracing::info!("update downloaded and verified");
            eng.post(|a, _| {
                a.updates.got = None;
                a.updates.note = "Windows will ask for permission. MooDeX then installs and opens again.".into();
            });
            // The same switches the earlier app's updater uses: progress only, reopen afterwards, an update.
            let start = move || moodex_winproc::open_program(&file, "/P /R /UPDATE");
            match tokio::task::spawn_blocking(start).await {
                Ok(Ok(())) => Ok(()),
                Ok(Err(e)) => {
                    tracing::warn!(error = %e, "installer did not start");
                    Err(ApiError::new("update", "The installer did not start, so nothing changed. You can try again."))
                }
                Err(e) => Err(ApiError::new("update", e.to_string())),
            }
        };
        self.eng.run(work, |a, ctx, r| {
            a.updates.busy = false;
            a.updates.got = None;
            match r {
                Ok(()) => a.quit(ctx),
                Err(e) => (a.updates.note, a.updates.bad) = (e.message, true),
            }
        });
    }

    #[cfg(feature = "tour")]
    pub fn demo_update(&mut self, part: Option<u64>) {
        let package = Package { signature: String::new(), url: format!("{HOME}v9.9.9/MooDeX_9.9.9_x64-setup.exe") };
        self.updates = Updates {
            busy: part.is_some(),
            note: if part.is_some() { String::new() } else { "MooDeX 9.9.9 is available. You have 2.1.0.".into() },
            found: Some(Release {
                version: "9.9.9".into(),
                notes: "- **A made-up release.** Only for this picture.".into(),
                platforms: HashMap::from([("windows-x86_64".to_string(), package)]),
            }),
            got: part.map(|n| Arc::new(Got { now: AtomicU64::new(n), all: AtomicU64::new(6_332_886) })),
            ..Updates::default()
        };
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    // Made with a throwaway key: "a pretend installer", signed for version 9.9.9.
    const KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEI5QTg4RERGOUVDNDg5MDMKUldRRGljU2UzNDJvdWMrMXl0cGd1dzAvNG1RZ3l6NTBTaDhHWFlGTmkxaGY1T1hTeWR1cTJTQ00K";
    const SIG: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVRRGljU2UzNDJvdVNlZEVUN2E4Sko5WGJEdS8wcDdWTEtwSlp4Y0VZNHpMY0JxT3BwUS91akY4MVhIT1JKM1dTMU1xai9HeGxjR1dzODlKcE5FdWtrNWxvOStYRGdYQ0EwPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk4MTU4MjY0CWZpbGU6c2FtcGxlLmJpbgl2ZXJzaW9uOjkuOS45Ci8yZnhubS9LOW9OWjh5L3VoU2FCRzB4WGtYSUJpYkxscVNGenFWc2Z5bDNGSTdiL0poRENoR004ci96NDlYM2hROTFhUVIyZzJJOGVRc2NpTmxlT0F3PT0K";
    const FILE: &[u8] = b"a pretend installer";

    #[test]
    fn only_later_versions_count() {
        assert!(newer("2.0.12", "2.0.11"));
        assert!(newer("v2.1.0", "2.0.99"));
        assert!(!newer("2.0.11", "2.0.11"));
        assert!(!newer("2.0.9", "2.0.11"));
        assert!(!newer("soon", "2.0.11"));
        assert!(!newer("", "2.0.11"));
    }

    #[test]
    fn only_the_signed_file_passes() {
        assert!(genuine(FILE, SIG, KEY, "9.9.9"));
        // Damaged, posing as another version, signed by someone else, or not signed at all.
        assert!(!genuine(b"a pretend installeR", SIG, KEY, "9.9.9"));
        assert!(!genuine(FILE, SIG, KEY, "9.9.10"));
        assert!(!genuine(FILE, SIG, &our_key().unwrap(), "9.9.9"));
        assert!(!genuine(FILE, "", KEY, "9.9.9"));
        assert!(!genuine(FILE, "bm90IGEgc2lnbmF0dXJl", KEY, "9.9.9"));
    }

    #[test]
    fn notes_read_as_plain_text() {
        let r = Release {
            version: "9.9.9".into(),
            notes: "### Added\n- **One.** With `code`.\n".into(),
            platforms: HashMap::new(),
        };
        assert_eq!(r.plain_notes(), "Added\n\u{2022} One. With code.");
    }

    #[test]
    fn installers_come_only_from_our_releases() {
        let release = |url: &str| -> Release {
            let p = serde_json::json!({ "windows-x86_64": { "signature": "s", "url": url } });
            serde_json::from_value(serde_json::json!({ "version": "9.9.9", "platforms": p })).unwrap()
        };
        assert!(release(&format!("{HOME}v9.9.9/MooDeX_9.9.9_x64-setup.exe")).package().is_some());
        assert!(release("https://example.com/MooDeX_9.9.9_x64-setup.exe").package().is_none());
        assert!(release(&format!("{HOME}v9.9.9/MooDeX.msi")).package().is_none());
    }

    // Downloads the public release: cargo test -p moodex-native -- --ignored
    #[tokio::test]
    #[ignore = "needs the internet"]
    async fn the_public_release_passes() {
        let r = ask().await.unwrap();
        let got = Arc::new(Got::default());
        let file = fetch(r.clone(), Arc::clone(&got)).await.unwrap();
        assert_eq!(got.part(), Some(1.0));
        assert!(std::fs::metadata(&file).unwrap().len() > 1_000_000);
        std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
        let fake = Release { version: "99.0.0".into(), ..r };
        assert!(fetch(fake, got).await.is_err());
    }
}
