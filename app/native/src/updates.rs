// updates.rs - Ask GitHub whether a newer MooDeX is out; downloading it is left to the release page.

use crate::app::{App, Tone};
use crate::error::{ApiError, ApiResult};
use serde::Deserialize;
use std::time::Duration;

const FEED: &str = "https://github.com/InoshMatheesha/MooDeX/releases/latest/download/latest.json";

#[derive(Debug, Clone, Deserialize)]
pub struct Release {
    pub version: String,
    #[serde(default)]
    pub notes: String,
}

#[derive(Default)]
pub struct Updates {
    pub busy: bool,
    pub found: Option<Release>,
    pub note: String,
}

// Whether `new` is a later version than `now`; anything unreadable never counts as newer.
pub fn newer(new: &str, now: &str) -> bool {
    let parts = |v: &str| -> Option<Vec<u64>> {
        v.trim().trim_start_matches('v').split(['-', '+']).next()?.split('.').map(|x| x.parse().ok()).collect()
    };
    matches!((parts(new), parts(now)), (Some(a), Some(b)) if a > b)
}

async fn ask() -> ApiResult<Release> {
    let offline = |_| ApiError::new("update", "Could not reach GitHub. Check your internet connection.");
    let c = reqwest::Client::builder().timeout(Duration::from_secs(20)).build().map_err(offline)?;
    let r = c.get(FEED).header("User-Agent", "MooDeX").send().await.map_err(offline)?;
    if !r.status().is_success() {
        return Err(ApiError::new("update", format!("GitHub answered with an error ({}).", r.status().as_u16())));
    }
    let text = r.text().await.map_err(offline)?;
    serde_json::from_str(&text).map_err(|_| ApiError::new("update", "The release information could not be read."))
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
                a.toast(format!("MooDeX {} is available. See Settings, Updates.", r.version), Tone::Info);
                a.updates.found = Some(r);
            }
            Ok(_) => tracing::info!("MooDeX is up to date"),
            Err(e) => tracing::info!(error = %e.message, "update check skipped"),
        });
    }

    pub fn check_updates(&mut self) {
        self.updates.busy = true;
        self.updates.note = "Asking GitHub for a new release...".into();
        self.eng.run(ask(), |a, _, r| {
            let u = &mut a.updates;
            u.busy = false;
            u.found = None;
            match r {
                Ok(r) if newer(&r.version, env!("CARGO_PKG_VERSION")) => {
                    u.note = format!("MooDeX {} is available. You have {}.", r.version, env!("CARGO_PKG_VERSION"));
                    u.found = Some(r);
                }
                Ok(_) => u.note = format!("You're up to date (MooDeX {}).", env!("CARGO_PKG_VERSION")),
                Err(e) => u.note = e.message,
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::newer;

    #[test]
    fn only_later_versions_count() {
        assert!(newer("2.0.12", "2.0.11"));
        assert!(newer("v2.1.0", "2.0.99"));
        assert!(!newer("2.0.11", "2.0.11"));
        assert!(!newer("2.0.9", "2.0.11"));
        assert!(!newer("soon", "2.0.11"));
        assert!(!newer("", "2.0.11"));
    }
}
