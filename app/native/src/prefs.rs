// prefs.rs - Small per-PC choices of the window: its place, each library's filter and sort, dismissed duplicates.

use camino::{Utf8Path, Utf8PathBuf};
use moodex_core::{SortOrder, Status};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ViewPrefs {
    pub status: Option<Status>,
    pub sort: SortOrder,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    // x, y, width, height in points.
    pub window: Option<[f32; 4]>,
    pub maximized: bool,
    pub library: ViewPrefs,
    pub pc: ViewPrefs,
    pub not_duplicates: BTreeSet<String>,
    #[serde(skip)]
    file: Utf8PathBuf,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            window: None,
            maximized: false,
            library: ViewPrefs { status: None, sort: SortOrder::Title },
            pc: ViewPrefs { status: None, sort: SortOrder::LastPlayed },
            not_duplicates: BTreeSet::new(),
            file: Utf8PathBuf::new(),
        }
    }
}

impl Prefs {
    // A missing or damaged file simply means defaults.
    pub fn load(root: &Utf8Path) -> Self {
        let file = root.join("native-window.json");
        let mut p: Self =
            std::fs::read_to_string(&file).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        p.file = file;
        p
    }

    pub fn save(&self) {
        let Ok(b) = serde_json::to_vec_pretty(self) else { return };
        if let Err(e) = moodex_store::write_atomic(&self.file, &b) {
            tracing::warn!(error = %e, "could not save window preferences");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_survive_a_restart_and_damage() {
        let dir = std::env::temp_dir().join(format!("moodex-prefs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap_or_default();
        let Ok(root) = Utf8PathBuf::from_path_buf(dir.clone()) else { return };
        let mut p = Prefs::load(&root);
        assert_eq!(p.pc.sort, SortOrder::LastPlayed);
        p.library.status = Some(Status::Completed);
        p.not_duplicates.insert("a+b".into());
        p.save();
        assert_eq!(Prefs::load(&root), p);
        std::fs::write(&p.file, "{broken").unwrap_or_default();
        assert_eq!(Prefs::load(&root).library.status, None);
        std::fs::remove_dir_all(&dir).unwrap_or_default();
    }
}
