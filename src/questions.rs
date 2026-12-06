//! The questions and the bank that provides them: the user's file in
//! the data directory, the packaged TOML resource, or the embedded
//! fallback set — whichever is the first that parses.

use gtk::glib;
use serde::Deserialize;
use std::path::Path;
use std::sync::{LazyLock, OnceLock};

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
    pub money_earned_if_answered: String,
    pub lifeline_fifty_fifty_hide: [char; 2],
    pub lifeline_call_answer: String,
    pub lifeline_audience_answer: String,
    /// The prize is a safe haven: a wrong answer later in the game
    /// still pays the highest cleared haven.
    #[serde(default)]
    pub milestone: bool,
}

/// The number of questions in one game: bigger sets are sampled down to
/// this many, smaller sets play in full.
pub const GAME_QUESTION_COUNT: usize = 15;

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
        if self.answers.iter().any(|answer| answer.trim().is_empty()) {
            return Err("an answer is empty".to_owned());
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
        if !self
            .money_earned_if_answered
            .chars()
            .skip(1)
            .any(|ch| ch.is_ascii_digit())
        {
            return Err("the money has no number".to_owned());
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
        Ok(())
    }
}

/// The questions the game plays: the user file if it parses, otherwise
/// the packaged TOML resource, otherwise the embedded set.
pub(crate) fn questions() -> &'static [Question] {
    static BANK: OnceLock<Vec<Question>> = OnceLock::new();
    BANK.get_or_init(|| {
        user_file_questions()
            .or_else(packaged_questions)
            .unwrap_or_else(|| embedded_questions().to_vec())
    })
}

/// The user's questions file: `~/.local/share/<application_id>/questions.toml`.
/// `None` when it is missing or invalid — a warning is printed in the
/// latter case.
fn user_file_questions() -> Option<Vec<Question>> {
    let path = glib::user_data_dir()
        .join(APPLICATION_ID)
        .join("questions.toml");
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

/// The questions for one game, drawn from the loaded bank.
pub(crate) fn game_questions() -> Vec<Question> {
    pick_questions(questions(), GAME_QUESTION_COUNT)
}

/// Pick `count` questions from `pool` for one game. Pools of `count` or
/// fewer play in full, in file order; bigger pools are sampled at random
/// — a partial Fisher–Yates shuffle over the indices — and the picked
/// questions keep their file order, so a difficulty progression survives
/// the sampling. Public (doc-hidden) for the tests.
#[doc(hidden)]
pub fn pick_questions(pool: &[Question], count: usize) -> Vec<Question> {
    if pool.len() <= count {
        return pool.to_vec();
    }
    let mut indices: Vec<usize> = (0..pool.len()).collect();
    for i in 0..count {
        let j = i + glib::random_int_range(0, (indices.len() - i) as i32) as usize;
        indices.swap(i, j);
    }
    let mut picked = indices[..count].to_vec();
    picked.sort_unstable();
    picked.iter().map(|&index| pool[index].clone()).collect()
}

/// Parse the TOML question set and check every question.
fn parse_and_validate(text: &str) -> Result<Vec<Question>, String> {
    let file: QuestionsFile = toml::from_str(text).map_err(|error| error.to_string())?;
    if file.questions.is_empty() {
        return Err("the question set is empty".to_owned());
    }
    for (index, question) in file.questions.iter().enumerate() {
        question
            .validate()
            .map_err(|error| format!("question {index}: {error}"))?;
    }
    Ok(file.questions)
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
