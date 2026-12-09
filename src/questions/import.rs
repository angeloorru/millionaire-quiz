//! The user's questions file: reading, installing and the
//! font-coverage warning. The import path is the one place untrusted
//! input reaches the game, so a file is validated before it touches
//! disk.

use gtk::glib;
use gtk::pango;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use crate::APPLICATION_ID;

use super::{Question, parse_and_validate, parse_questions, reload_questions};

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
pub(crate) fn user_file_questions() -> Option<Vec<Question>> {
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

/// Write `text` to `path` atomically (temp file + rename), creating
/// the parent directory. The file is data, not a secret, so the mode
/// is 0644.
pub(crate) fn write_text_file(path: &Path, text: &str) -> Result<(), String> {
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
