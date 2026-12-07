//! The questions and the bank that provides them: the user's file in
//! the data directory, the packaged TOML resource, or the embedded
//! fallback set — whichever is the first that parses.

use gtk::glib;
use serde::Deserialize;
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
/// position, so the ladder is always this one — the file's own prize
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
/// would clip. 38 characters — the length of "Answer one is
/// deliberately long so you" — is the longest that sits comfortably.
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
        // spaces only — `£100A` or `£100 (shared)` are not prizes.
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
        // four A-D entries with numbers, written on one line — the game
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

/// The cached question bank: loaded on first use and reloaded when a
/// file is imported. The GTK thread is the only user, and a running
/// game owns its own copy of the questions, so a plain mutex is enough.
static BANK: Mutex<Option<Vec<Question>>> = Mutex::new(None);

fn bank() -> MutexGuard<'static, Option<Vec<Question>>> {
    BANK.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn load_bank() -> Vec<Question> {
    user_file_questions()
        .or_else(packaged_questions)
        .unwrap_or_else(|| embedded_questions().to_vec())
}

/// The questions the game plays: the user file if it parses, otherwise
/// the packaged TOML resource, otherwise the embedded set. Cloned from
/// the cached bank, which an import can replace.
pub(crate) fn questions() -> Vec<Question> {
    bank().get_or_insert_with(load_bank).clone()
}

/// Re-read the user file, packaged resource and embedded fallback in
/// that order and replace the cached bank; returns the new count.
/// Public (doc-hidden) for the tests.
#[doc(hidden)]
pub fn reload_questions() -> usize {
    let questions = load_bank();
    let count = questions.len();
    *bank() = Some(questions);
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
/// invalid — a warning is printed in the latter case.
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
fn packaged_questions() -> Option<Vec<Question>> {
    let bytes = gtk::gio::resources_lookup_data(
        &format!("{RESOURCE_BASE}/questions.toml"),
        gtk::gio::ResourceLookupFlags::NONE,
    )
    .ok()?;
    let text = String::from_utf8_lossy(&bytes);
    match parse_and_validate(&text) {
        Ok(questions) => Some(questions),
        Err(error) => {
            eprintln!("Ignoring invalid packaged questions: {error}");
            None
        }
    }
}

/// Read, parse and validate the question set in `path`. Public
/// (doc-hidden) for the tests.
#[doc(hidden)]
pub fn load_questions_from_path(path: &Path) -> Result<Vec<Question>, String> {
    let text = std::fs::read_to_string(path).map_err(|error| error.to_string())?;
    parse_and_validate(&text)
}

/// The questions for one game, drawn from the loaded bank and stamped
/// with the standard ladder.
pub(crate) fn game_questions() -> Vec<Question> {
    assign_ladder(pick_questions(&questions(), GAME_QUESTION_COUNT))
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
/// every game — including Play Again — draws a fresh random selection
/// in a fresh random order, so no two games play alike. Pools of
/// `count` or fewer play in full, shuffled. Public (doc-hidden) for
/// the tests.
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
    // A full Fisher-Yates shuffle of the picked set: the game order is
    // as random as the selection.
    for i in (1..picked.len()).rev() {
        let j = glib::random_int_range(0, (i + 1) as i32) as usize;
        picked.swap(i, j);
    }
    picked
}

/// Parse the TOML question set and check every question, collecting
/// one "question N: ..." entry per invalid question.
fn parse_questions(text: &str) -> Result<Vec<Question>, Vec<String>> {
    let file: QuestionsFile = toml::from_str(text).map_err(|error| vec![error.to_string()])?;
    if file.questions.is_empty() {
        return Err(vec!["the question set is empty".to_owned()]);
    }
    let errors: Vec<String> = file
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
/// the parent directory. The questions file is data, not a secret, so
/// the mode is 0644.
fn write_questions_file(path: &Path, text: &str) -> Result<(), String> {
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
    write_questions_file(path, text).map_err(|error| vec![error])?;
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

/// The questions compiled into the binary: the last-resort fallback when
/// neither the user file nor the packaged file is usable. Mirrors the
/// packaged `questions.toml` (see the test that pins this).
pub fn embedded_questions() -> &'static [Question] {
    static EMBEDDED: LazyLock<Vec<Question>> = LazyLock::new(|| {
        vec![
            Question {
                question: "Which of these colours is a ripe banana most likely to be?".to_owned(),
                answers: ["Yellow", "Blue", "Purple", "Orange"].map(str::to_owned),
                correct_answer: 'A',
                money_earned_if_answered: "£100".to_owned(),
                milestone: false,
                lifeline_fifty_fifty_hide: ['B', 'C'],
                lifeline_call_answer: "I've never seen a blue or purple\n banana, so I'd say yellow."
                    .to_owned(),
                lifeline_audience_answer: "The audience has voted:\nA: 96%\nB: 1%\nC: 1%\nD: 2%"
                    .to_owned(),
            },
            Question {
                question: "How many legs does a spider have?".to_owned(),
                answers: ["Six", "Eight", "Ten", "Twelve"].map(str::to_owned),
                correct_answer: 'B',
                money_earned_if_answered: "£200".to_owned(),
                milestone: false,
                lifeline_fifty_fifty_hide: ['A', 'C'],
                lifeline_call_answer: "I've never counted them myself,\n but eight sounds about right."
                    .to_owned(),
                lifeline_audience_answer: "The audience has voted:\nA: 3%\nB: 94%\nC: 2%\nD: 1%"
                    .to_owned(),
            },
            Question {
                question: "What is the capital city of France?".to_owned(),
                answers: ["Paris", "Lyon", "Marseille", "Nice"].map(str::to_owned),
                correct_answer: 'A',
                money_earned_if_answered: "£300".to_owned(),
                milestone: false,
                lifeline_fifty_fifty_hide: ['B', 'C'],
                lifeline_call_answer: "That one is easy, it's Paris\n for sure.".to_owned(),
                lifeline_audience_answer: "The audience has voted:\nA: 98%\nB: 1%\nC: 1%\nD: 0%"
                    .to_owned(),
            },
            Question {
                question: "Which planet is known as the Red Planet?".to_owned(),
                answers: ["Venus", "Mars", "Jupiter", "Saturn"].map(str::to_owned),
                correct_answer: 'B',
                money_earned_if_answered: "£500".to_owned(),
                milestone: false,
                lifeline_fifty_fifty_hide: ['A', 'C'],
                lifeline_call_answer: "It's Mars, I'd put money on it.\n Well, if I had any."
                    .to_owned(),
                lifeline_audience_answer: "The audience has voted:\nA: 2%\nB: 95%\nC: 2%\nD: 1%"
                    .to_owned(),
            },
            Question {
                question: "What sort of animal is Walt Disney's Dumbo?".to_owned(),
                answers: ["Deer", "Rabbit", "Elephant", "Donkey"].map(str::to_owned),
                correct_answer: 'C',
                money_earned_if_answered: "£1,000".to_owned(),
                milestone: true,
                lifeline_fifty_fifty_hide: ['A', 'D'],
                lifeline_call_answer: "Dumbo was the Elephant,\n wasn't it?".to_owned(),
                lifeline_audience_answer: "The audience has voted:\nA: 7%\nB: 3%\nC: 80%\nD: 10%"
                    .to_owned(),
            },
            Question {
                question: "What do bees produce that people collect from hives?".to_owned(),
                answers: ["Honey", "Milk", "Syrup", "Jam"].map(str::to_owned),
                correct_answer: 'A',
                money_earned_if_answered: "£2,000".to_owned(),
                milestone: false,
                lifeline_fifty_fifty_hide: ['B', 'D'],
                lifeline_call_answer: "Bees make honey, everyone\n knows that.".to_owned(),
                lifeline_audience_answer: "The audience has voted:\nA: 97%\nB: 1%\nC: 1%\nD: 1%"
                    .to_owned(),
            },
            Question {
                question: "A sports team playing in its own arena is said to have what type of advantage?"
                    .to_owned(),
                answers: ["Homecoming", "Home depot", "Home court", "Home sweet home"]
                    .map(str::to_owned),
                correct_answer: 'C',
                money_earned_if_answered: "£4,000".to_owned(),
                milestone: false,
                lifeline_fifty_fifty_hide: ['D', 'A'],
                lifeline_call_answer: "I'm pretty sure it's home court.".to_owned(),
                lifeline_audience_answer:
                    "The audience has voted:\nA: 1%\nB: 0%\nC: 99%\nD: 0%".to_owned(),
            },
            Question {
                question: "In which of these games do players use a paddle to hit the ball?"
                    .to_owned(),
                answers: ["Ping-Pong", "Water polo", "Shuffleboard", "Football"]
                    .map(str::to_owned),
                correct_answer: 'A',
                money_earned_if_answered: "£8,000".to_owned(),
                milestone: false,
                lifeline_fifty_fifty_hide: ['B', 'D'],
                lifeline_call_answer: "I don't know what Shuffleboard\n is but that would be my answer."
                    .to_owned(),
                lifeline_audience_answer: "The audience has voted:\nA: 90%\nB: 2%\nC: 3%\nD: 5%"
                    .to_owned(),
            },
            Question {
                question: "A dermatologist is best suited to treat which of these medical conditions?"
                    .to_owned(),
                answers: ["Headache", "Cavity", "Heart murmur", "Skin rash"].map(str::to_owned),
                correct_answer: 'D',
                money_earned_if_answered: "£16,000".to_owned(),
                milestone: false,
                lifeline_fifty_fifty_hide: ['C', 'A'],
                lifeline_call_answer: "It's definitely a heart murmur.\n Just kidding, I think derma\n means skin."
                    .to_owned(),
                lifeline_audience_answer:
                    "The audience has voted:\nA: 19%\nB: 28%\nC: 14%\nD: 58%".to_owned(),
            },
            Question {
                question: "The ancient Incan ruins of Machu Picchu are in which country?"
                    .to_owned(),
                answers: ["Peru", "Argentina", "Chile", "Mexico"].map(str::to_owned),
                correct_answer: 'A',
                money_earned_if_answered: "£32,000".to_owned(),
                milestone: true,
                lifeline_fifty_fifty_hide: ['C', 'D'],
                lifeline_call_answer: "I saw this on Discovery channel\n - it's in Peru.".to_owned(),
                lifeline_audience_answer:
                    "The audience has voted:\nA: 51%\nB: 30%\nC: 13%\nD: 21%".to_owned(),
            },
            Question {
                question: "What is the Celsius equivalent of 77 degrees Fahrenheit?".to_owned(),
                answers: ["15", "20", "25", "30"].map(str::to_owned),
                correct_answer: 'C',
                money_earned_if_answered: "£64,000".to_owned(),
                milestone: false,
                lifeline_fifty_fifty_hide: ['D', 'B'],
                lifeline_call_answer: "I think that 100 F is about 30 in\n celsius. So I will say 15."
                    .to_owned(),
                lifeline_audience_answer:
                    "The audience has voted:\nA: 11%\nB: 21%\nC: 59%\nD: 9%".to_owned(),
            },
            Question {
                question: "Which of these names is not in the title of a Shakespeare play?"
                    .to_owned(),
                answers: ["Hamlet", "Romeo", "Macbeth", "Darren"].map(str::to_owned),
                correct_answer: 'D',
                money_earned_if_answered: "£125,000".to_owned(),
                milestone: false,
                lifeline_fifty_fifty_hide: ['A', 'B'],
                lifeline_call_answer: "I know that Hamlet and Romeo\n are but Darren looks like\n it could be the one that is not."
                    .to_owned(),
                lifeline_audience_answer: "The audience has voted:\nA: 2%\nB: 7%\nC: 38%\nD: 53%"
                    .to_owned(),
            },
            Question {
                question: "What does the word loquacious mean?".to_owned(),
                answers: ["Angry", "Chatty", "Beautiful", "Shy"].map(str::to_owned),
                correct_answer: 'B',
                money_earned_if_answered: "£250,000".to_owned(),
                milestone: false,
                lifeline_fifty_fifty_hide: ['C', 'D'],
                lifeline_call_answer: "Hmm, I don't know... But\n if I had to guess I would\n say chatty."
                    .to_owned(),
                lifeline_audience_answer: "The audience has voted:\nA: 3%\nB: 87%\nC: 4%\nD: 6%"
                    .to_owned(),
            },
            Question {
                question: "The word \"aristocracy\" literally means power in the hands of whom?"
                    .to_owned(),
                answers: ["The few", "The best", "The barons", "The rich"].map(str::to_owned),
                correct_answer: 'A',
                money_earned_if_answered: "£500,000".to_owned(),
                milestone: false,
                lifeline_fifty_fifty_hide: ['B', 'C'],
                lifeline_call_answer: "I know it's not the best. I think\n it's the few or the rich."
                    .to_owned(),
                lifeline_audience_answer:
                    "The audience has voted:\nA: 85%\nB: 3%\nC: 27%\nD: 16%".to_owned(),
            },
            Question {
                question: "Construction of which of these famous landmarks was completed first?"
                    .to_owned(),
                answers: [
                    "Empire State Building".to_owned(),
                    "Royal Albert Hall".to_owned(),
                    "Eiffel Tower".to_owned(),
                    "Big Ben Clock Tower".to_owned(),
                ],
                correct_answer: 'D',
                money_earned_if_answered: "£1,000,000".to_owned(),
                milestone: true,
                lifeline_fifty_fifty_hide: ['A', 'B'],
                lifeline_call_answer: "To be honest, I really don't know.\n My wild guess is the Eiffel Tower."
                    .to_owned(),
                lifeline_audience_answer: "The audience has voted:\nA: 9%\nB: 7%\nC: 24%\nD: 62%"
                    .to_owned(),
            },
        ]
    });
    &EMBEDDED
}
