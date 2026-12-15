//! The persisted game statistics: games played and won, the win
//! streaks, the best ladder position, the answer and lifeline counts
//! and the per-tier correct rates. Saved as TOML next to the play
//! history, so the numbers survive restarts.

use gtk::glib;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use crate::APPLICATION_ID;
use crate::questions::write_text_file;

/// The persisted statistics. Every field keeps counting until the
/// user clears them; fields missing from older files default to
/// zero.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct Stats {
    #[serde(default)]
    pub games_played: u64,
    #[serde(default)]
    pub games_won: u64,
    /// The consecutive wins ending with the last game.
    #[serde(default)]
    pub current_streak: u64,
    #[serde(default)]
    pub best_streak: u64,
    /// The highest question number reached (1-based).
    #[serde(default)]
    pub best_question: u64,
    #[serde(default)]
    pub answers_correct: u64,
    #[serde(default)]
    pub answers_total: u64,
    #[serde(default)]
    pub lifeline_fifty_fifty: u64,
    #[serde(default)]
    pub lifeline_call: u64,
    #[serde(default)]
    pub lifeline_audience: u64,
    /// Correct answers per difficulty tier: tier name -> (correct,
    /// total). A verdict on a levelled question records its tier; an
    /// unlevelled one records nothing. Empty (and hidden in the UI)
    /// until the first tiered answer; an empty map stays out of the
    /// file.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub tier_correct: BTreeMap<String, (u64, u64)>,
}

/// The three lifelines.
#[derive(Clone, Copy)]
pub(crate) enum Lifeline {
    FiftyFifty,
    Call,
    Audience,
}

impl Stats {
    /// Record one answered question's verdict.
    pub(crate) fn answer_verdict(&mut self, correct: bool) {
        self.answers_total += 1;
        if correct {
            self.answers_correct += 1;
        }
    }

    /// Record a shown question: the highest ladder position reached.
    pub(crate) fn question_shown(&mut self, number: u64) {
        self.best_question = self.best_question.max(number);
    }

    /// Record a lifeline use.
    pub(crate) fn lifeline_used(&mut self, lifeline: Lifeline) {
        match lifeline {
            Lifeline::FiftyFifty => self.lifeline_fifty_fifty += 1,
            Lifeline::Call => self.lifeline_call += 1,
            Lifeline::Audience => self.lifeline_audience += 1,
        }
    }

    /// Record a finished game: a win extends the streak, anything
    /// else resets it.
    pub(crate) fn game_finished(&mut self, won: bool) {
        self.games_played += 1;
        if won {
            self.games_won += 1;
            self.current_streak += 1;
            self.best_streak = self.best_streak.max(self.current_streak);
        } else {
            self.current_streak = 0;
        }
    }

    /// Record a tiered answer's outcome. The verdict calls this for
    /// levelled questions; the tests also record tiers through the
    /// window hook.
    pub(crate) fn tier_result(&mut self, tier: &str, correct: bool) {
        let entry = self.tier_correct.entry(tier.to_owned()).or_insert((0, 0));
        entry.1 += 1;
        if correct {
            entry.0 += 1;
        }
    }
}

/// The statistics, loaded lazily from the stats file and written back
/// after each game. Like the bank, the GTK thread is the only user,
/// so a plain mutex is enough.
static STATS: Mutex<Option<Stats>> = Mutex::new(None);

pub(crate) fn stats() -> MutexGuard<'static, Option<Stats>> {
    STATS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The stats file: `~/.local/share/<application id>/stats.toml`, next
/// to the play history.
pub(crate) fn stats_path() -> PathBuf {
    glib::user_data_dir()
        .join(APPLICATION_ID)
        .join("stats.toml")
}

/// Read the statistics from `path`; a missing file and an invalid one
/// are both errors - the caller decides the fallback. Public
/// (doc-hidden) for the tests.
#[doc(hidden)]
pub fn load_stats_from(path: &Path) -> Result<Stats, String> {
    let contents = std::fs::read_to_string(path)
        .map_err(|error| format!("could not read {}: {error}", path.display()))?;
    toml::from_str(&contents)
        .map_err(|error| format!("could not parse {}: {error}", path.display()))
}

/// Write `stats` to `path` atomically (temp file + rename). Public
/// (doc-hidden) for the tests.
#[doc(hidden)]
pub fn save_stats_to(path: &Path, stats: &Stats) -> Result<(), String> {
    let contents = toml::to_string(stats)
        .map_err(|error| format!("could not serialise the statistics: {error}"))?;
    write_text_file(path, &contents)
}

/// The loaded statistics: a fresh default on first run and when the
/// file is missing or invalid (a warning is printed in the latter
/// case).
pub(crate) fn load_stats() -> Stats {
    let path = stats_path();
    if !path.exists() {
        return Stats::default();
    }
    match load_stats_from(&path) {
        Ok(stats) => stats,
        Err(error) => {
            glib::g_warning!(
                crate::APPLICATION_ID,
                "Ignoring the statistics {}: {error}",
                path.display()
            );
            Stats::default()
        }
    }
}

/// Run `update` against the cached statistics, loading them from the
/// file on first use. The changes persist with the next `save_stats`.
pub(crate) fn update(update: impl FnOnce(&mut Stats)) {
    let mut guard = stats();
    if guard.is_none() {
        *guard = Some(load_stats());
    }
    update(guard.as_mut().expect("the statistics were just loaded"));
}

/// A snapshot of the cached statistics, for the stats page.
pub(crate) fn snapshot() -> Stats {
    let mut guard = stats();
    if guard.is_none() {
        *guard = Some(load_stats());
    }
    guard
        .as_ref()
        .expect("the statistics were just loaded")
        .clone()
}

/// Persist the cached statistics; a failure is printed and does not
/// stop the game - the numbers then only cover the current session.
pub(crate) fn save_stats() {
    let guard = stats();
    let Some(stats) = guard.as_ref() else {
        return;
    };
    if let Err(error) = save_stats_to(&stats_path(), stats) {
        glib::g_warning!(
            crate::APPLICATION_ID,
            "Could not save the statistics: {error}"
        );
    }
}

/// Reset the statistics: delete the file and drop the cache, so the
/// next access starts from a fresh default.
pub(crate) fn reset() {
    let _ = std::fs::remove_file(stats_path());
    *stats() = None;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A unique scratch path for a test: each test gets its own, so
    /// they can run in parallel without clobbering each other.
    fn scratch(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "millionaire-quiz-stats-{name}-{}",
            std::process::id()
        ))
    }

    #[test]
    fn defaults_are_zero() {
        assert_eq!(
            Stats::default(),
            Stats {
                games_played: 0,
                games_won: 0,
                current_streak: 0,
                best_streak: 0,
                best_question: 0,
                answers_correct: 0,
                answers_total: 0,
                lifeline_fifty_fifty: 0,
                lifeline_call: 0,
                lifeline_audience: 0,
                tier_correct: BTreeMap::new(),
            }
        );
    }

    #[test]
    fn load_and_save_round_trip() {
        let path = scratch("round-trip");
        let stats = Stats {
            games_played: 7,
            games_won: 3,
            current_streak: 2,
            best_streak: 4,
            best_question: 15,
            answers_correct: 61,
            answers_total: 75,
            lifeline_fifty_fifty: 5,
            lifeline_call: 2,
            lifeline_audience: 1,
            tier_correct: BTreeMap::from([("easy".to_owned(), (10, 10))]),
        };
        save_stats_to(&path, &stats).expect("saving the statistics failed");
        assert_eq!(load_stats_from(&path), Ok(stats));
        let saved = std::fs::read_to_string(&path).expect("the saved file exists");
        assert!(
            saved.contains("games_played = 7") && saved.contains("easy"),
            "the statistics were not saved: {saved}"
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_missing_file_is_an_error() {
        assert!(load_stats_from(&scratch("missing")).is_err());
    }

    #[test]
    fn malformed_statistics_are_rejected() {
        let path = scratch("malformed");
        std::fs::write(&path, "not toml at all").expect("writing the scratch file failed");
        assert!(load_stats_from(&path).is_err());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn older_files_with_missing_fields_default_to_zero() {
        let path = scratch("partial");
        std::fs::write(&path, "games_played = 3\ngames_won = 1\n")
            .expect("writing the scratch file failed");
        let stats = load_stats_from(&path).expect("a partial file loads");
        assert_eq!(stats.games_played, 3);
        assert_eq!(stats.games_won, 1);
        assert_eq!(stats.answers_total, 0, "missing fields default to zero");
        assert!(stats.tier_correct.is_empty());
        let _ = std::fs::remove_file(&path);
    }
}
