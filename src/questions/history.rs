//! The persisted no-repeat cycle: the question texts played so far,
//! saved as TOML next to the questions file, so the no-repeat
//! guarantee survives restarts.

use gtk::glib;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use crate::APPLICATION_ID;

use super::import::write_text_file;

/// The persisted no-repeat history: the question texts played so far
/// in the current cycle. Stored as TOML next to the questions file, so
/// the no-repeat guarantee survives restarts.
#[derive(Default, Deserialize, Serialize)]
struct PlayHistory {
    #[serde(default)]
    played: Vec<String>,
}

/// The questions played in the current cycle, loaded lazily from the
/// play-history file and written back after each game. Like the bank,
/// the GTK thread is the only user, so a plain mutex is enough.
static PLAYED: Mutex<Option<HashSet<String>>> = Mutex::new(None);

pub(crate) fn played() -> MutexGuard<'static, Option<HashSet<String>>> {
    PLAYED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The play history file: `~/.local/share/<application id>/play-history.toml`,
/// next to the user's questions file.
pub(crate) fn play_history_path() -> PathBuf {
    glib::user_data_dir()
        .join(APPLICATION_ID)
        .join("play-history.toml")
}

/// Read the play history from `path`; a missing file and an invalid
/// one are both errors - the caller decides the fallback. Public
/// (doc-hidden) for the tests.
#[doc(hidden)]
pub fn load_play_history_from(path: &Path) -> Result<HashSet<String>, String> {
    let contents = std::fs::read_to_string(path)
        .map_err(|error| format!("could not read {}: {error}", path.display()))?;
    let history: PlayHistory = toml::from_str(&contents)
        .map_err(|error| format!("could not parse {}: {error}", path.display()))?;
    Ok(history.played.into_iter().collect())
}

/// Write `played` to `path` atomically (temp file + rename), sorted so
/// the file is stable and readable. Public (doc-hidden) for the tests.
#[doc(hidden)]
pub fn save_play_history_to(path: &Path, played: &HashSet<String>) -> Result<(), String> {
    let mut played: Vec<String> = played.iter().cloned().collect();
    played.sort_unstable();
    let contents = toml::to_string(&PlayHistory { played })
        .map_err(|error| format!("could not serialise the play history: {error}"))?;
    write_text_file(path, &contents)
}

/// The saved play history: an empty set on first run and when the file
/// is missing or invalid (a warning is printed in the latter case).
pub(crate) fn load_play_history() -> HashSet<String> {
    let path = play_history_path();
    if !path.exists() {
        return HashSet::new();
    }
    match load_play_history_from(&path) {
        Ok(played) => played,
        Err(error) => {
            glib::g_warning!(
                crate::APPLICATION_ID,
                "Ignoring the play history {}: {error}",
                path.display()
            );
            HashSet::new()
        }
    }
}

/// Save the play history; a failure is printed and does not stop the
/// game - the guarantee then only covers the current session.
pub(crate) fn save_play_history(played: &HashSet<String>) {
    if let Err(error) = save_play_history_to(&play_history_path(), played) {
        glib::g_warning!(
            crate::APPLICATION_ID,
            "Could not save the play history: {error}"
        );
    }
}
