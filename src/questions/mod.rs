//! The questions and the bank that provides them: the user's file in
//! the data directory, or the packaged TOML resource compiled into
//! the binary - whichever is the first that parses. Games draw through
//! a no-repeat cycle (see `draw_game_questions`), or through the
//! tiered blocks when the bank carries `level` fields (see
//! `draw_tiered_game_questions`); the cycle's persistence lives in
//! `history`, and the user file's reading, installing and font checks
//! live in `import`.

mod history;
mod import;

use gtk::glib;
use serde::Deserialize;
use std::collections::HashSet;
use std::sync::{LazyLock, Mutex, MutexGuard};

use crate::RESOURCE_BASE;
use crate::settings::Currency;

pub(crate) use history::{load_play_history, play_history_path, played, save_play_history};
pub use history::{load_play_history_from, save_play_history_to};
pub(crate) use import::user_file_questions;
pub(crate) use import::write_text_file;
pub use import::{
    install_user_questions, install_user_questions_at, load_questions_from_path,
    missing_font_scripts, user_questions_path,
};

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
    /// Optional difficulty tier: one of `easy`, `medium`, `hard`,
    /// `genius`. Absent means unlevelled. A bad value is rejected by
    /// `validate` (not by serde) so it gets the "question N:" error
    /// like every other problem.
    #[serde(default)]
    pub level: Option<String>,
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

/// A question's difficulty tier. A levelled game draws its fifteen
/// questions in ladder order: rungs 1-4 easy, 5-8 medium, 9-12 hard
/// and 13-15 genius, shuffled within each block. Files with no level
/// anywhere keep the original uniform draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tier {
    Easy,
    Medium,
    Hard,
    Genius,
}

impl Tier {
    /// The tiers in ladder order.
    pub const ALL: [Tier; 4] = [Tier::Easy, Tier::Medium, Tier::Hard, Tier::Genius];

    /// The file name of the tier: the exact lowercase string the
    /// `level` field carries.
    pub fn name(self) -> &'static str {
        match self {
            Tier::Easy => "easy",
            Tier::Medium => "medium",
            Tier::Hard => "hard",
            Tier::Genius => "genius",
        }
    }

    /// The tier for a `level` string: a case-insensitive match
    /// against the four names, ignoring surrounding spaces, so a
    /// file is never rejected for writing `Easy` or ` easy `.
    /// Anything else is not a tier.
    pub fn from_name(name: &str) -> Option<Tier> {
        let name = name.trim();
        Tier::ALL
            .into_iter()
            .find(|tier| name.eq_ignore_ascii_case(tier.name()))
    }

    /// The number of ladder rungs the tier fills in one game. The
    /// quotas sum to `GAME_QUESTION_COUNT`.
    pub fn quota(self) -> usize {
        match self {
            Tier::Easy | Tier::Medium | Tier::Hard => 4,
            Tier::Genius => 3,
        }
    }
}

/// The longest question text the board can show: seven lines of the
/// 58-character banana question, the worst case that still fits.
const MAX_QUESTION_CHARS: usize = 406;

/// The longest Latin answer: the answer buttons do not wrap, so
/// longer texts would clip. 38 characters - the length of "Answer one
/// is deliberately long so you" - is the longest that sits
/// comfortably.
const MAX_ANSWER_CHARS: usize = 38;

/// The longest answer in the CJK scripts, whose glyphs are about
/// twice as wide as the Latin average: 20 characters fill the button
/// (measured by `examples/non_latin_board_probe.rs`). Real words in
/// these scripts are a handful of characters, so the limit never
/// binds on genuine answers - it rejects phrases posing as one.
const CJK_ANSWER_CHARS: usize = 20;

/// The longest answer in the Arabic-script languages (Arabic, Farsi),
/// whose joined glyphs run wider than Latin: 32 characters fit the
/// button (Farsi is the widest; measured by the same probe).
const ARABIC_ANSWER_CHARS: usize = 32;

/// The script a character outside basic ASCII belongs to, for the
/// per-script answer limits and the font-coverage report: the scripts
/// a questions file is likely to use. `None` is not "no script": it
/// covers the punctuation, spaces, marks and currency symbols that
/// ship with (or belong to a neighbouring letter of) every font,
/// which are never checked alone.
pub(crate) fn script_name(ch: char) -> Option<&'static str> {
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

/// The answer length limit for `text`: the strictest of the scripts
/// its characters belong to, so a mixed answer cannot overflow with
/// its widest glyphs.
fn answer_limit(text: &str) -> usize {
    let mut limit = MAX_ANSWER_CHARS;
    for ch in text.chars() {
        limit = match script_name(ch) {
            Some("Chinese") | Some("Japanese") => limit.min(CJK_ANSWER_CHARS),
            Some("Arabic") => limit.min(ARABIC_ANSWER_CHARS),
            _ => limit,
        };
    }
    limit
}

/// The longest lifeline text: the lifeline box is compact (a couple
/// of lines at the design size), so a wall of text would not fit the
/// game-show look. The longest text in the bundled game is 89
/// characters; 120 leaves comfortable headroom.
const MAX_LIFELINE_CHARS: usize = 120;

/// The answer letter ('A'..='D') for an answer button index.
pub fn answer_letter(index: usize) -> char {
    (b'A' + index as u8) as char
}

/// The answer button index (0..=3) for an answer letter ('A'..='D',
/// lower case accepted).
pub fn answer_index(letter: char) -> usize {
    (letter.to_ascii_uppercase() as u8 - b'A') as usize
}

impl Question {
    /// The index of the correct answer button.
    pub fn correct_index(&self) -> usize {
        answer_index(self.correct_answer)
    }

    /// The question's difficulty tier: `None` when the file left the
    /// level out (or, defensively, carries a name that is not one of
    /// the four).
    pub fn tier(&self) -> Option<Tier> {
        self.level.as_deref().and_then(Tier::from_name)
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
            let limit = answer_limit(answer);
            if answer.chars().count() > limit {
                return Err(format!(
                    "answer {} is longer than {limit} characters in its script",
                    answer_letter(index)
                ));
            }
        }
        let correct = self.correct_answer.to_ascii_uppercase();
        if !('A'..='D').contains(&correct) {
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
        if first.eq_ignore_ascii_case(&second) {
            return Err("the 50/50 lifeline hides the same answer twice".to_owned());
        }
        for hidden in [first, second] {
            let upper = hidden.to_ascii_uppercase();
            if !('A'..='D').contains(&upper) {
                return Err(format!("the 50/50 lifeline hides invalid answer {hidden}"));
            }
            if upper == correct {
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
        // A present level must be one of the four tier names, exactly.
        if let Some(level) = &self.level
            && Tier::from_name(level).is_none()
        {
            return Err(format!(
                "the level \"{level}\" is not one of easy, medium, hard or genius"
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

/// The byte index of each audience entry: an A-D letter (upper or
/// lower case) at the start of the text or after whitespace,
/// followed by `:` and a number. Validation and the display
/// formatter share this rule.
fn audience_entries(text: &str) -> Vec<usize> {
    let mut entries = Vec::new();
    let mut at_boundary = true;
    for (index, ch) in text.char_indices() {
        let candidate = at_boundary
            && ('A'..='D').contains(&ch.to_ascii_uppercase())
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
        seen[(letter.to_ascii_uppercase() as u8 - b'A') as usize] = true;
    }
    seen
}

/// One A-D entry per line: the header stays on its own line and the
/// entries are trimmed. A lower-case entry letter displays as upper
/// case; text already broken with `\n` comes out otherwise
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
    lines
        .into_iter()
        .map(|line| {
            let mut chars = line.chars();
            match chars.next() {
                Some(first)
                    if ('a'..='d').contains(&first)
                        && line[first.len_utf8()..].starts_with(':') =>
                {
                    first.to_ascii_uppercase().to_string() + chars.as_str()
                }
                _ => line.to_owned(),
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The cached question bank: loaded on first use and reloaded when a
/// file is imported. The GTK thread is the only user, and a running
/// game owns its own copy of the questions, so a plain mutex is enough.
static BANK: Mutex<Option<Vec<Question>>> = Mutex::new(None);

fn bank() -> MutexGuard<'static, Option<Vec<Question>>> {
    BANK.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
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

/// The questions for one game, drawn from the loaded bank and stamped
/// with the standard ladder. A bank with levels draws the tier blocks
/// (see `draw_tiered_game_questions`); one without keeps the original
/// uniform no-repeat cycle (see `draw_game_questions`). Either way the
/// cycle is saved so the guarantee survives restarts.
pub(crate) fn game_questions() -> Vec<Question> {
    let pool = questions();
    let mut guard = played();
    let seen = guard.get_or_insert_with(load_play_history);
    let (picked, history) = draw_for_game(&pool, seen);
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

/// The questions for one game: tiered when the pool carries levels,
/// the uniform no-repeat cycle otherwise. A file with no `level`
/// anywhere plays exactly as it always has. Public (doc-hidden) for
/// the tests.
#[doc(hidden)]
pub fn draw_for_game(
    pool: &[Question],
    played: &HashSet<String>,
) -> (Vec<Question>, HashSet<String>) {
    if pool.iter().any(|question| question.level.is_some()) {
        draw_tiered_game_questions(pool, played)
    } else {
        draw_game_questions(pool, GAME_QUESTION_COUNT, played)
    }
}

/// Draw one game from a levelled pool in ladder order: rungs 1-4 easy,
/// 5-8 medium, 9-12 hard, 13-15 genius, shuffled within each block.
/// The no-repeat cycle runs per tier: a block first takes its own
/// tier's unseen questions, then unlevelled ones, then repeats its own
/// tier (restarting that tier's cycle), and only then borrows other
/// tiers' unseen questions - so a levelled bank's top rungs never
/// silently become easier questions. A pool of `GAME_QUESTION_COUNT`
/// or fewer plays in full, tier blocks in order with unlevelled
/// questions last. Returns the picked questions (unstamped) and the
/// updated history. Public (doc-hidden) for the tests.
#[doc(hidden)]
pub fn draw_tiered_game_questions(
    pool: &[Question],
    played: &HashSet<String>,
) -> (Vec<Question>, HashSet<String>) {
    let mut history = played.clone();
    // A replaced bank can invalidate the history: forget the questions
    // an import removed, so they never leak back into the saved file.
    history.retain(|text| pool.iter().any(|question| &question.question == text));

    // A small bank plays in full every game: there is no wider
    // selection to cycle through, and no tier has its quota anyway.
    // The order still climbs the blocks.
    if pool.len() <= GAME_QUESTION_COUNT {
        let mut picked = Vec::with_capacity(pool.len());
        for tier in Tier::ALL {
            let mut block: Vec<Question> = pool
                .iter()
                .filter(|question| question.tier() == Some(tier))
                .cloned()
                .collect();
            shuffle(&mut block);
            picked.extend(block);
        }
        let mut unlevelled: Vec<Question> = pool
            .iter()
            .filter(|question| question.tier().is_none())
            .cloned()
            .collect();
        shuffle(&mut unlevelled);
        picked.extend(unlevelled);
        history.extend(picked.iter().map(|question| question.question.clone()));
        return (picked, history);
    }

    let mut picked = Vec::with_capacity(GAME_QUESTION_COUNT);
    // The questions already in this game's blocks, so no question can
    // appear on two rungs.
    let mut used: HashSet<String> = HashSet::new();
    // The tiers whose cycle restarts with this game: after the draw,
    // their history is exactly this game's picks of their questions.
    let mut restarted: Vec<Tier> = Vec::new();

    // A block's next batch: up to `count` of `candidates`, marked used
    // as they land in the block.
    fn take(
        block: &mut Vec<Question>,
        used: &mut HashSet<String>,
        candidates: Vec<Question>,
        count: usize,
    ) {
        let fresh = pick_questions(&candidates, count);
        used.extend(fresh.iter().map(|question| question.question.clone()));
        block.extend(fresh);
    }

    for tier in Tier::ALL {
        let mut block = Vec::new();
        let mut need = tier.quota();

        // 1. This tier's own unseen questions.
        let candidates: Vec<Question> = pool
            .iter()
            .filter(|question| {
                question.tier() == Some(tier)
                    && !history.contains(&question.question)
                    && !used.contains(&question.question)
            })
            .cloned()
            .collect();
        let count = need.min(candidates.len());
        take(&mut block, &mut used, candidates, count);
        need -= count;

        // 2. Unlevelled unseen questions fill any shortfall.
        if need > 0 {
            let candidates: Vec<Question> = pool
                .iter()
                .filter(|question| {
                    question.tier().is_none()
                        && !history.contains(&question.question)
                        && !used.contains(&question.question)
                })
                .cloned()
                .collect();
            let count = need.min(candidates.len());
            take(&mut block, &mut used, candidates, count);
            need -= count;
        }

        // 3. This tier's seen questions: the tier restarts its own
        // cycle, keeping its difficulty on the ladder instead of
        // borrowing easier questions first.
        if need > 0 {
            let candidates: Vec<Question> = pool
                .iter()
                .filter(|question| {
                    question.tier() == Some(tier)
                        && history.contains(&question.question)
                        && !used.contains(&question.question)
                })
                .cloned()
                .collect();
            if !candidates.is_empty() {
                restarted.push(tier);
                let count = need.min(candidates.len());
                take(&mut block, &mut used, candidates, count);
                need -= count;
            }
        }

        // 4. Other tiers' unseen questions, in ladder order: a file
        // with no questions of this tier still fills the block.
        for other in Tier::ALL {
            if need == 0 || other == tier {
                continue;
            }
            let candidates: Vec<Question> = pool
                .iter()
                .filter(|question| {
                    question.tier() == Some(other)
                        && !history.contains(&question.question)
                        && !used.contains(&question.question)
                })
                .cloned()
                .collect();
            let count = need.min(candidates.len());
            take(&mut block, &mut used, candidates, count);
            need -= count;
        }

        // 5. Anything already played, as a last resort.
        if need > 0 {
            let candidates: Vec<Question> = pool
                .iter()
                .filter(|question| {
                    history.contains(&question.question) && !used.contains(&question.question)
                })
                .cloned()
                .collect();
            let count = need.min(candidates.len());
            take(&mut block, &mut used, candidates, count);
            need -= count;
        }

        debug_assert_eq!(need, 0, "a pool larger than one game always fills a block");
        shuffle(&mut block);
        picked.extend(block);
    }

    // Commit the restarts: a restarted tier's history becomes exactly
    // its picks this game (wherever they landed), so its next cycle
    // starts fresh. Non-restarted tiers keep their entries and gain
    // this game's picks.
    for tier in restarted {
        history.retain(|text| {
            !pool
                .iter()
                .any(|question| question.tier() == Some(tier) && &question.question == text)
        });
    }
    history.extend(picked.iter().map(|question| question.question.clone()));
    (picked, history)
}

/// Parse the TOML question set and check every question, collecting
/// one "question N: ..." entry per invalid question.
pub(crate) fn parse_questions(text: &str) -> Result<Vec<Question>, Vec<String>> {
    let file: QuestionsFile = toml::from_str(text).map_err(|error| vec![error.to_string()])?;
    if file.questions.is_empty() {
        return Err(vec!["the question set is empty".to_owned()]);
    }
    // Canonicalise what the author typed: answer letters become
    // upper case and level names lower case with no surrounding
    // spaces, so the rest of the game never has to care how the
    // file wrote them.
    let mut questions = file.questions;
    for question in &mut questions {
        question.correct_answer = question.correct_answer.to_ascii_uppercase();
        question.lifeline_fifty_fifty_hide = [
            question.lifeline_fifty_fifty_hide[0].to_ascii_uppercase(),
            question.lifeline_fifty_fifty_hide[1].to_ascii_uppercase(),
        ];
        if let Some(level) = &mut question.level {
            *level = level.trim().to_lowercase();
        }
    }
    let mut errors: Vec<String> = questions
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
    for (index, question) in questions.iter().enumerate() {
        if !seen.insert(question.question.as_str()) {
            errors.push(format!(
                "question {}: the same question text appears more than once in the set",
                index + 1
            ));
        }
    }
    if errors.is_empty() {
        Ok(questions)
    } else {
        Err(errors)
    }
}

/// Parse the TOML question set and check every question; on failure
/// the first problem found is returned.
pub(crate) fn parse_and_validate(text: &str) -> Result<Vec<Question>, String> {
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
