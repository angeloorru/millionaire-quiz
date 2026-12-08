//! The questions and the bank that provides them: the user's file in
//! the data directory, or the packaged TOML resource compiled into
//! the binary - whichever is the first that parses. Games draw through
//! a no-repeat cycle (see `draw_game_questions`) whose history is
//! saved next to the questions file.

use gtk::glib;
use gtk::pango;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, MutexGuard};

use crate::settings::Currency;
use crate::{APPLICATION_ID, RESOURCE_BASE};

/// The TOML top level: a `[[questions]]` list. The key defaults to an
/// empty list so a missing `questions` key is reported as an empty set
/// rather than a parse error.
#[derive(Deserialize)]
struct QuestionsFile {
    #[serde(default)]
    questions: Vec<Question>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Question {
    pub question: String,
    pub answers: [String; 4],
    pub correct_answer: char,
    /// The prize shown in the question files is documentation only:
    /// the game assigns the standard ladder at game start (see
    /// `assign_ladder`). When present it must still look like a
    /// prize, so an invalid value is rejected rather than ignored.
    #[serde(default = "default_money")]
    pub money_earned_if_answered: String,
    pub lifeline_fifty_fifty_hide: [char; 2],
    pub lifeline_call_answer: String,
    pub lifeline_audience_answer: String,
    /// Ignored for user files: the havens are the ladder's fixed
    /// positions, assigned at game start.
    #[serde(default)]
    pub milestone: bool,
}

/// The money field's fallback when a user file omits it: the game
/// replaces the value with the ladder's anyway.
fn default_money() -> String {
    "£100".to_owned()
}

/// The number of questions in one game: bigger sets are sampled down to
/// this many, smaller sets play in full.
pub const GAME_QUESTION_COUNT: usize = 15;

/// The show's prize ladder, easiest first. The game owns the ladder:
/// questions drawn for a game are stamped with these prizes by
/// position, so the ladder is always this one - the file's own prize
/// values are never used.
pub const LADDER_PRIZES: [&str; GAME_QUESTION_COUNT] = [
    "£100",
    "£200",
    "£300",
    "£500",
    "£1,000",
    "£2,000",
    "£4,000",
    "£8,000",
    "£16,000",
    "£32,000",
    "£64,000",
    "£125,000",
    "£250,000",
    "£500,000",
    "£1,000,000",
];

/// The ladder positions that are safe havens: £1,000, £32,000 and the
/// top prize.
pub const MILESTONE_POSITIONS: [usize; 3] = [4, 9, 14];

/// The longest question text the board can show: seven lines of the
/// 58-character banana question, the worst case that still fits.
const MAX_QUESTION_CHARS: usize = 406;

/// The longest answer: the answer buttons do not wrap, so longer texts
/// would clip. 38 characters - the length of "Answer one is
/// deliberately long so you" - is the longest that sits comfortably.
const MAX_ANSWER_CHARS: usize = 38;

/// The longest lifeline text: the lifeline box is compact (a couple
/// of lines at the design size), so a wall of text would not fit the
/// game-show look. The longest text in the bundled game is 89
/// characters; 120 leaves comfortable headroom.
const MAX_LIFELINE_CHARS: usize = 120;

/// The answer letter ('A'..='D') for an answer button index.
pub fn answer_letter(index: usize) -> char {
    (b'A' + index as u8) as char
}

/// The answer button index (0..=3) for an answer letter ('A'..='D').
pub fn answer_index(letter: char) -> usize {
    (letter as u8 - b'A') as usize
}

impl Question {
    /// The index of the correct answer button.
    pub fn correct_index(&self) -> usize {
        answer_index(self.correct_answer)
    }

    /// Check the data invariants the game relies on. Returns the first
    /// problem found.
    pub fn validate(&self) -> Result<(), String> {
        if self.question.trim().is_empty() {
            return Err("the question text is empty".to_owned());
        }
        if self.question.chars().count() > MAX_QUESTION_CHARS {
            return Err(format!(
                "the question text is longer than {MAX_QUESTION_CHARS} characters"
            ));
        }
        if self.answers.iter().any(|answer| answer.trim().is_empty()) {
            return Err("an answer is empty".to_owned());
        }
        for (index, answer) in self.answers.iter().enumerate() {
            if answer.chars().count() > MAX_ANSWER_CHARS {
                return Err(format!(
                    "answer {} is longer than {MAX_ANSWER_CHARS} characters",
                    answer_letter(index)
                ));
            }
        }
        if !('A'..='D').contains(&self.correct_answer) {
            return Err(format!(
                "the correct answer {} is not A-D",
                self.correct_answer
            ));
        }
        // The prize may use any of the supported currency symbols; the
        // display currency swaps them all. Anything else (a bare
        // number, ¥, ...) is rejected, as is a symbol with no number
        // behind it.
        if !self
            .money_earned_if_answered
            .starts_with(Currency::is_symbol)
        {
            return Err(
                "the money does not start with a supported currency symbol (£, € or $)".to_owned(),
            );
        }
        // The number comes right after the symbol: `£100`, not
        // `£%40`, `£ 100` or a bare `£`.
        if !self
            .money_earned_if_answered
            .chars()
            .nth(1)
            .is_some_and(|ch| ch.is_ascii_digit())
        {
            return Err("the money has no number right after the currency symbol".to_owned());
        }
        // And it stays a number: digits, thousands separators and
        // spaces only - `£100A` or `£100 (shared)` are not prizes.
        if !self
            .money_earned_if_answered
            .chars()
            .skip(2)
            .all(|ch| ch.is_ascii_digit() || ch == ',' || ch == '.' || ch == ' ')
        {
            return Err(
                "the money is not a number (write digits, commas and spaces, like £1,000)"
                    .to_owned(),
            );
        }
        let [first, second] = self.lifeline_fifty_fifty_hide;
        if first == second {
            return Err("the 50/50 lifeline hides the same answer twice".to_owned());
        }
        for hidden in [first, second] {
            if !('A'..='D').contains(&hidden) {
                return Err(format!("the 50/50 lifeline hides invalid answer {hidden}"));
            }
            if hidden == self.correct_answer {
                return Err("the 50/50 lifeline hides the correct answer".to_owned());
            }
        }
        if self.lifeline_call_answer.trim().is_empty()
            || self.lifeline_audience_answer.trim().is_empty()
        {
            return Err("a lifeline answer is empty".to_owned());
        }
        if self.lifeline_call_answer.chars().count() > MAX_LIFELINE_CHARS {
            return Err(format!(
                "the call lifeline text is longer than {MAX_LIFELINE_CHARS} characters"
            ));
        }
        if self.lifeline_audience_answer.chars().count() > MAX_LIFELINE_CHARS {
            return Err(format!(
                "the audience lifeline text is longer than {MAX_LIFELINE_CHARS} characters"
            ));
        }
        // The audience answer follows the show's format: a header and
        // four A-D entries with numbers, written on one line - the game
        // breaks them into lines itself, so the file never needs `\n`.
        let seen = audience_entry_letters(&self.lifeline_audience_answer);
        if let Some(letter) = ['A', 'B', 'C', 'D']
            .into_iter()
            .find(|letter| !seen[(*letter as u8 - b'A') as usize])
        {
            return Err(format!(
                "the audience answer has no {letter} entry with a number \
                 (write A: 96% B: 1% C: 1% D: 2%)"
            ));
        }
        Ok(())
    }
}

/// The byte index of each audience entry: an uppercase A-D letter at
/// the start of the text or after whitespace, followed by `:` and a
/// number. Validation and the display formatter share this rule.
fn audience_entries(text: &str) -> Vec<usize> {
    let mut entries = Vec::new();
    let mut at_boundary = true;
    for (index, ch) in text.char_indices() {
        let candidate = at_boundary
            && ('A'..='D').contains(&ch)
            && text[index + ch.len_utf8()..].starts_with(':');
        if candidate {
            let after = &text[index + ch.len_utf8() + 1..];
            if after
                .trim_start()
                .chars()
                .next()
                .is_some_and(|ch| ch.is_ascii_digit())
            {
                entries.push(index);
            }
        }
        at_boundary = ch.is_whitespace();
    }
    entries
}

/// Which of the four letters have a numbered audience entry.
fn audience_entry_letters(text: &str) -> [bool; 4] {
    let mut seen = [false; 4];
    for index in audience_entries(text) {
        let letter = text[index..]
            .chars()
            .next()
            .expect("an entry starts with its letter");
        seen[(letter as u8 - b'A') as usize] = true;
    }
    seen
}

/// One A-D entry per line: the header stays on its own line and the
/// entries are trimmed. Text already broken with `\n` comes out
/// unchanged. Public (doc-hidden) for the tests.
#[doc(hidden)]
pub fn format_audience_answer(text: &str) -> String {
    let mut lines = Vec::new();
    let mut start = 0;
    for index in audience_entries(text) {
        let segment = text[start..index].trim();
        if !segment.is_empty() {
            lines.push(segment);
        }
        start = index;
    }
    let tail = text[start..].trim();
    if !tail.is_empty() {
        lines.push(tail);
    }
    lines.join("\n")
}

/// The script a character outside basic ASCII belongs to, for the
/// font-coverage report: the scripts a questions file is likely to use.
/// `None` is not "no script": it covers the punctuation, spaces, marks
/// and currency symbols that ship with (or belong to a neighbouring
/// letter of) every font, which are never checked alone.
fn script_name(ch: char) -> Option<&'static str> {
    match ch {
        '\u{00A0}'..='\u{024F}' => Some("Latin"),
        '\u{0370}'..='\u{03FF}' => Some("Greek"),
        '\u{0400}'..='\u{052F}' => Some("Cyrillic"),
        '\u{0590}'..='\u{05FF}' => Some("Hebrew"),
        '\u{0600}'..='\u{06FF}'
        | '\u{0750}'..='\u{077F}'
        | '\u{08A0}'..='\u{08FF}'
        | '\u{FB50}'..='\u{FDFF}'
        | '\u{FE70}'..='\u{FEFF}' => Some("Arabic"),
        '\u{0900}'..='\u{097F}' => Some("Devanagari"),
        '\u{0980}'..='\u{09FF}' => Some("Bengali"),
        '\u{0B80}'..='\u{0BFF}' => Some("Tamil"),
        '\u{0E00}'..='\u{0E7F}' => Some("Thai"),
        '\u{3040}'..='\u{30FF}' | '\u{31F0}'..='\u{31FF}' | '\u{FF66}'..='\u{FF9D}' => {
            Some("Japanese")
        }
        '\u{1100}'..='\u{11FF}' | '\u{3130}'..='\u{318F}' | '\u{AC00}'..='\u{D7AF}' => {
            Some("Korean")
        }
        '\u{3000}'..='\u{303F}'
        | '\u{3400}'..='\u{4DBF}'
        | '\u{4E00}'..='\u{9FFF}'
        | '\u{F900}'..='\u{FAFF}'
        | '\u{20000}'..='\u{2FA1F}' => Some("Chinese"),
        _ => None,
    }
}

/// The scripts among the question texts whose characters have no font
/// on this system, shaped with the same Pango machinery the board
/// renders with (`context`). Scripts with full coverage are not
/// listed; unknown characters outside the named scripts are reported
/// as "symbols". Public (doc-hidden) for the tests and the import
/// warning in `window.rs`.
#[doc(hidden)]
pub fn missing_font_scripts(context: &pango::Context, questions: &[Question]) -> Vec<&'static str> {
    // Never checked alone: plain ASCII (every font has it), combining
    // marks and variation selectors (they belong to a neighbouring
    // letter), punctuation, joiners and currency symbols (every font
    // or shared fallback).
    let relevant = |ch: char| {
        !ch.is_ascii()
            && !matches!(
                ch,
                '\u{0300}'..='\u{036F}' // combining marks
                    | '\u{1AB0}'..='\u{1AFF}'
                    | '\u{1DC0}'..='\u{1DFF}'
                    | '\u{20D0}'..='\u{20FF}'
                    | '\u{FE00}'..='\u{FE0F}' // variation selectors
                    | '\u{2000}'..='\u{206F}' // punctuation, joiners
                    | '\u{20A0}'..='\u{20CF}' // currency symbols
            )
    };
    let chars: std::collections::BTreeSet<char> = questions
        .iter()
        .flat_map(|question| {
            question
                .question
                .chars()
                .chain(question.answers.iter().flat_map(|answer| answer.chars()))
                .chain(question.money_earned_if_answered.chars())
                .chain(question.lifeline_call_answer.chars())
                .chain(question.lifeline_audience_answer.chars())
        })
        .filter(|&ch| relevant(ch))
        .collect();
    let mut missing = std::collections::BTreeSet::new();
    let layout = pango::Layout::new(context);
    for ch in chars {
        layout.set_text(&ch.to_string());
        if layout.unknown_glyphs_count() > 0 {
            missing.insert(script_name(ch).unwrap_or("symbols"));
        }
    }
    missing.into_iter().collect()
}

/// The cached question bank: loaded on first use and reloaded when a
/// file is imported. The GTK thread is the only user, and a running
/// game owns its own copy of the questions, so a plain mutex is enough.
static BANK: Mutex<Option<Vec<Question>>> = Mutex::new(None);

fn bank() -> MutexGuard<'static, Option<Vec<Question>>> {
    BANK.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn load_bank() -> Vec<Question> {
    user_file_questions().unwrap_or_else(|| embedded_questions().to_vec())
}

/// The questions the game plays: the user file if it parses, otherwise
/// the packaged question bank. Cloned from the cached bank, which an
/// import can replace.
pub(crate) fn questions() -> Vec<Question> {
    bank().get_or_insert_with(load_bank).clone()
}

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

fn played() -> MutexGuard<'static, Option<HashSet<String>>> {
    PLAYED
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The play history file: `~/.local/share/<application id>/play-history.toml`,
/// next to the user's questions file.
fn play_history_path() -> PathBuf {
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
fn load_play_history() -> HashSet<String> {
    let path = play_history_path();
    if !path.exists() {
        return HashSet::new();
    }
    match load_play_history_from(&path) {
        Ok(played) => played,
        Err(error) => {
            eprintln!("Ignoring the play history {}: {error}", path.display());
            HashSet::new()
        }
    }
}

/// Save the play history; a failure is printed and does not stop the
/// game - the guarantee then only covers the current session.
fn save_play_history(played: &HashSet<String>) {
    if let Err(error) = save_play_history_to(&play_history_path(), played) {
        eprintln!("Could not save the play history: {error}");
    }
}

/// Re-read the user file and replace the cached bank; returns the new
/// count. The play history is cleared too: a new bank starts a new
/// cycle, and the old history names questions that may no longer
/// exist. Public (doc-hidden) for the tests.
#[doc(hidden)]
pub fn reload_questions() -> usize {
    let questions = load_bank();
    let count = questions.len();
    *bank() = Some(questions);
    *played() = Some(HashSet::new());
    let _ = std::fs::remove_file(play_history_path());
    count
}

/// The user's questions file: `~/.local/share/<application_id>/questions.toml`.
/// Public (doc-hidden) for the tests and the import.
#[doc(hidden)]
pub fn user_questions_path() -> PathBuf {
    glib::user_data_dir()
        .join(APPLICATION_ID)
        .join("questions.toml")
}

/// The questions in the user's file, or `None` when it is missing or
/// invalid - a warning is printed in the latter case.
fn user_file_questions() -> Option<Vec<Question>> {
    let path = user_questions_path();
    match load_questions_from_path(&path) {
        Ok(questions) => Some(questions),
        Err(error) if path.exists() => {
            eprintln!(
                "Ignoring invalid questions file {}: {error}",
                path.display()
            );
            None
        }
        Err(_) => None,
    }
}

/// The `questions.toml` compiled into the GResource bundle by `build.rs`.
/// Read, parse and validate the question set in `path`. Public
/// (doc-hidden) for the tests.
#[doc(hidden)]
pub fn load_questions_from_path(path: &Path) -> Result<Vec<Question>, String> {
    let text = std::fs::read_to_string(path).map_err(|error| error.to_string())?;
    parse_and_validate(&text)
}

/// The questions for one game, drawn from the loaded bank and stamped
/// with the standard ladder. The draw honours the no-repeat cycle (see
/// `draw_game_questions`): a question plays again only after most of
/// the bank has been seen, and the cycle is saved so the guarantee
/// survives restarts.
pub(crate) fn game_questions() -> Vec<Question> {
    let pool = questions();
    let mut guard = played();
    let seen = guard.get_or_insert_with(load_play_history);
    let (picked, history) = draw_game_questions(&pool, GAME_QUESTION_COUNT, seen);
    *seen = history;
    save_play_history(seen);
    assign_ladder(picked)
}

/// Stamp the ladder onto the picked questions by position: question 1
/// is worth £100, question 15 £1,000,000, and the havens sit at the
/// ladder's fixed positions. Whatever prize the file carried is
/// replaced. Public (doc-hidden) for the tests.
#[doc(hidden)]
pub fn assign_ladder(mut picked: Vec<Question>) -> Vec<Question> {
    for (index, question) in picked.iter_mut().enumerate() {
        question.money_earned_if_answered = LADDER_PRIZES[index].to_owned();
        question.milestone = MILESTONE_POSITIONS.contains(&index);
    }
    picked
}

/// Pick `count` questions from `pool` for one game and shuffle them:
/// a fresh random selection in a fresh random order. Pools of `count`
/// or fewer play in full, shuffled. The no-repeat cycle (see
/// `draw_game_questions`) wraps this sampling. Public (doc-hidden)
/// for the tests.
#[doc(hidden)]
pub fn pick_questions(pool: &[Question], count: usize) -> Vec<Question> {
    let mut picked = if pool.len() <= count {
        pool.to_vec()
    } else {
        // A partial Fisher-Yates shuffle over the indices: the first
        // `count` entries are the random sample.
        let mut indices: Vec<usize> = (0..pool.len()).collect();
        for i in 0..count {
            let j = i + glib::random_int_range(0, (indices.len() - i) as i32) as usize;
            indices.swap(i, j);
        }
        indices[..count]
            .iter()
            .map(|&index| pool[index].clone())
            .collect()
    };
    shuffle(&mut picked);
    picked
}

/// A full Fisher-Yates shuffle of `questions` in place: the game order
/// is as random as the selection.
fn shuffle(questions: &mut [Question]) {
    for i in (1..questions.len()).rev() {
        let j = glib::random_int_range(0, (i + 1) as i32) as usize;
        questions.swap(i, j);
    }
}

/// Draw `count` questions for one game, honouring the no-repeat cycle:
/// questions played earlier in the cycle (the `played` set) are left
/// out until fewer than `count` unseen questions remain. Then the
/// unseen ones all play, the rest of the game tops up from the whole
/// bank, and the cycle restarts with this game's questions - so a
/// question can only play again after most of the bank has been seen.
/// A bank of `count` or fewer plays in full every game. Returns the
/// picked questions (unstamped) and the updated cycle history. Public
/// (doc-hidden) for the tests.
#[doc(hidden)]
pub fn draw_game_questions(
    pool: &[Question],
    count: usize,
    played: &HashSet<String>,
) -> (Vec<Question>, HashSet<String>) {
    let mut history = played.clone();
    // A replaced bank can invalidate the history: forget the questions
    // an import removed, so they never leak back into the saved file.
    history.retain(|text| pool.iter().any(|question| &question.question == text));

    let unseen: Vec<Question> = pool
        .iter()
        .filter(|question| !history.contains(&question.question))
        .cloned()
        .collect();

    let mut new_cycle = false;
    let picked = if unseen.len() >= count {
        pick_questions(&unseen, count)
    } else if pool.len() <= count {
        // A bank that small plays in full every game: there is no
        // wider selection to cycle through.
        pick_questions(pool, count)
    } else {
        // The bank is running out of unseen questions: play them all
        // and top the game up from the rest of the bank. Repeats can
        // begin again from here - this game starts a new cycle.
        new_cycle = true;
        let mut picked = unseen;
        let rest: Vec<Question> = pool
            .iter()
            .filter(|question| !picked.iter().any(|kept| kept.question == question.question))
            .cloned()
            .collect();
        picked.extend(pick_questions(&rest, count - picked.len()));
        shuffle(&mut picked);
        picked
    };

    if new_cycle {
        history.clear();
    }
    history.extend(picked.iter().map(|question| question.question.clone()));
    (picked, history)
}

/// Parse the TOML question set and check every question, collecting
/// one "question N: ..." entry per invalid question.
fn parse_questions(text: &str) -> Result<Vec<Question>, Vec<String>> {
    let file: QuestionsFile = toml::from_str(text).map_err(|error| vec![error.to_string()])?;
    if file.questions.is_empty() {
        return Err(vec!["the question set is empty".to_owned()]);
    }
    let mut errors: Vec<String> = file
        .questions
        .iter()
        .enumerate()
        .filter_map(|(index, question)| {
            question.validate().err().map(|error| {
                // People count questions from one, not zero.
                format!("question {}: {error}", index + 1)
            })
        })
        .collect();
    // Every question in a set must be distinct: a game draws a random
    // sample of the bank, and the same text twice could make one game
    // ask the same question twice.
    let mut seen = std::collections::HashSet::new();
    for (index, question) in file.questions.iter().enumerate() {
        if !seen.insert(question.question.as_str()) {
            errors.push(format!(
                "question {}: the same question text appears more than once in the set",
                index + 1
            ));
        }
    }
    if errors.is_empty() {
        Ok(file.questions)
    } else {
        Err(errors)
    }
}

/// Parse the TOML question set and check every question; on failure
/// the first problem found is returned.
fn parse_and_validate(text: &str) -> Result<Vec<Question>, String> {
    parse_questions(text).map_err(|errors| {
        errors
            .into_iter()
            .next()
            .expect("a failed parse always reports at least one problem")
    })
}

/// Every problem in `text`: a TOML syntax error alone, or one
/// "question N: ..." entry per invalid question. Empty when valid.
/// Public (doc-hidden) for the tests and the import feedback.
#[doc(hidden)]
pub fn collect_questions_errors(text: &str) -> Vec<String> {
    parse_questions(text).err().unwrap_or_default()
}

/// Write `text` to `path` atomically (temp file + rename), creating
/// the parent directory. The file is data, not a secret, so the mode
/// is 0644.
fn write_text_file(path: &Path, text: &str) -> Result<(), String> {
    let parent = path.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(parent)
        .map_err(|error| format!("could not create {}: {error}", parent.display()))?;

    let temporary = path.with_extension("tmp");
    let write = || -> std::io::Result<()> {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o644)
            .open(&temporary)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()
    };
    if let Err(error) = write() {
        let _ = std::fs::remove_file(&temporary);
        return Err(format!("could not write {}: {error}", temporary.display()));
    }
    std::fs::rename(&temporary, path).map_err(|error| {
        let _ = std::fs::remove_file(&temporary);
        format!("could not replace {}: {error}", path.display())
    })
}

/// Parse `text`, then install it at `path`: the validation runs before
/// any filesystem change, so an invalid file never touches disk.
/// Returns the question count. Public (doc-hidden) for the tests.
#[doc(hidden)]
pub fn install_user_questions_at(text: &str, path: &Path) -> Result<usize, Vec<String>> {
    let questions = parse_questions(text)?;
    write_text_file(path, text).map_err(|error| vec![error])?;
    Ok(questions.len())
}

/// Install `text` as the user's questions file (replacing the old one,
/// if any) and reload the bank so the next game plays it. Public
/// (doc-hidden) for the tests; the welcome screen goes through
/// `MillionaireQuizWindow::import_questions_file`.
#[doc(hidden)]
pub fn install_user_questions(text: &str) -> Result<usize, Vec<String>> {
    let count = install_user_questions_at(text, &user_questions_path())?;
    reload_questions();
    Ok(count)
}

/// The questions compiled into the binary: the packaged `questions.toml`
/// resource. Public (doc-hidden) for the tests; the game plays these
/// when no valid user file exists. A missing or invalid packaged file
/// is a build defect - the tests load it, so it cannot ship broken.
pub fn embedded_questions() -> &'static [Question] {
    static PACKAGED: LazyLock<Vec<Question>> = LazyLock::new(|| {
        crate::register_resources();
        let bytes = gtk::gio::resources_lookup_data(
            &format!("{RESOURCE_BASE}/questions.toml"),
            gtk::gio::ResourceLookupFlags::NONE,
        )
        .expect("the packaged questions.toml is missing from the resource bundle");
        parse_and_validate(&String::from_utf8_lossy(&bytes))
            .expect("the packaged questions.toml failed validation")
    });
    &PACKAGED
}
