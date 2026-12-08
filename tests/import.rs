//! Integration test for the questions-file import: validating, copying
//! into the data directory, reloading the bank and reporting on the
//! welcome screen.
//!
//! This lives in its own file so it runs in its own process: the
//! scenarios mutate the question bank and the data directory, and the
//! bank is shared process-wide.
//!
//! The file dialog itself cannot be driven headlessly, so the tests
//! call `MillionaireQuizWindow::import_questions_file` directly with a
//! `gio::File` - the exact code the dialog callback runs.

use gtk::prelude::*;
use millionaire_quiz::window::MillionaireQuizWindow;
use std::path::{Path, PathBuf};

/// Set an environment variable for the whole test run. Edition 2024
/// marks `std::env::set_var` unsafe (it is not thread-safe), but the
/// tests only call this from the `Once` in `init`, before GTK or any
/// other thread starts.
fn set_test_env<K: AsRef<std::ffi::OsStr>, V: AsRef<std::ffi::OsStr>>(name: K, value: V) {
    // SAFETY: only called from `INIT.call_once` (see `init`), so no
    // other thread has been created yet.
    unsafe { std::env::set_var(name, value) }
}

/// Point the data and config dirs at scratch dirs, then initialize
/// GTK. Returns the scratch root so the test can clean it up.
fn init() -> PathBuf {
    static INIT: std::sync::Once = std::sync::Once::new();
    let root = std::env::temp_dir().join(format!("millionaire-quiz-import-{}", std::process::id()));
    INIT.call_once(|| {
        set_test_env("XDG_DATA_HOME", root.join("data"));
        set_test_env("XDG_CONFIG_HOME", root.join("config"));
        let config_dir = root
            .join("config")
            .join("io.github.angeloorru.millionaire-quiz");
        std::fs::create_dir_all(&config_dir).expect("could not create the scratch config dir");
        std::fs::write(config_dir.join("settings.toml"), "currency = \"GBP\"\n")
            .expect("could not write the settings file");
        // Mute the sounds like the other test binaries.
        set_test_env("MILLIONAIRE_QUIZ_SILENT", "1");
        gtk::init().expect("failed to initialize GTK");
        adw::init().expect("failed to initialize Adwaita");
    });
    root
}

/// The file the import installs: the game's data directory.
fn installed_path(root: &Path) -> PathBuf {
    root.join("data")
        .join("io.github.angeloorru.millionaire-quiz")
        .join("questions.toml")
}

/// Two valid questions, written the way the rules ask: one-line
/// audience answers, no `\n`.
const VALID_TOML: &str = "\
[[questions]]
question = \"Imported question one?\"
answers = [\"one\", \"two\", \"three\", \"four\"]
correct_answer = \"B\"
money_earned_if_answered = \"£42\"
lifeline_fifty_fifty_hide = [\"A\", \"D\"]
lifeline_call_answer = \"call a friend\"
lifeline_audience_answer = \"The audience has voted: A: 96% B: 1% C: 1% D: 2%\"

[[questions]]
question = \"Imported question two?\"
answers = [\"1\", \"2\", \"3\", \"4\"]
correct_answer = \"C\"
money_earned_if_answered = \"£43\"
lifeline_fifty_fifty_hide = [\"A\", \"B\"]
lifeline_call_answer = \"call a friend\"
lifeline_audience_answer = \"The audience has voted: A: 96% B: 1% C: 1% D: 2%\"
milestone = true
";

/// Two valid questions carrying a private-use character no shipped
/// font covers: the import succeeds, but the feedback warns in amber
/// instead of green.
const NO_FONT_TOML: &str = "\
[[questions]]
question = \"Question one with a marker \u{F0000}\"
answers = [\"one\", \"two\", \"three\", \"four\"]
correct_answer = \"A\"
lifeline_fifty_fifty_hide = [\"B\", \"C\"]
lifeline_call_answer = \"call a friend\"
lifeline_audience_answer = \"A: 1% B: 1% C: 1% D: 1%\"

[[questions]]
question = \"Question two without\"
answers = [\"1\", \"2\", \"3\", \"4\"]
correct_answer = \"B\"
lifeline_fifty_fifty_hide = [\"A\", \"D\"]
lifeline_call_answer = \"call a friend\"
lifeline_audience_answer = \"A: 1% B: 1% C: 1% D: 1%\"
";

/// Three questions, each with its own problem, so the feedback caps at
/// two errors plus the count.
const THREE_BAD: &str = "\
[[questions]]
question = \"\"
answers = [\"one\", \"two\", \"three\", \"four\"]
correct_answer = \"B\"
money_earned_if_answered = \"£1\"
lifeline_fifty_fifty_hide = [\"A\", \"D\"]
lifeline_call_answer = \"call a friend\"
lifeline_audience_answer = \"A: 1% B: 1% C: 1% D: 1%\"

[[questions]]
question = \"Two?\"
answers = [\"1\", \"2\", \"3\", \"4\"]
correct_answer = \"E\"
money_earned_if_answered = \"£2\"
lifeline_fifty_fifty_hide = [\"A\", \"B\"]
lifeline_call_answer = \"call a friend\"
lifeline_audience_answer = \"A: 1% B: 1% C: 1% D: 1%\"

[[questions]]
question = \"Three?\"
answers = [\"1\", \"2\", \"3\", \"4\"]
correct_answer = \"C\"
money_earned_if_answered = \"£3\"
lifeline_fifty_fifty_hide = [\"A\", \"B\"]
lifeline_call_answer = \"call a friend\"
lifeline_audience_answer = \"ask the audience\"
";

/// Write `contents` to a scratch file the import reads.
fn scratch_file(root: &Path, name: &str, contents: &[u8]) -> PathBuf {
    let path = root.join(name);
    std::fs::write(&path, contents).expect("could not write the scratch file");
    path
}

#[test]
fn import_scenarios() {
    let root = init();
    let app = adw::Application::builder()
        .application_id("io.github.angeloorru.millionaire-quiz.test")
        .build();
    let _ = app.register(gtk::gio::Cancellable::NONE);

    // A fresh game plays the 15 packaged questions.
    let window = MillionaireQuizWindow::new(&app);
    let widgets = window.widgets();
    widgets.btn_start.emit_clicked();
    assert_eq!(
        window.state().borrow().game_questions().len(),
        15,
        "the packaged set should play without a user file"
    );

    // 1. An invalid file: nothing is written, the running game keeps
    // its questions, and the feedback shows the first two errors plus
    // the count.
    let bad = scratch_file(&root, "bad.toml", THREE_BAD.as_bytes());
    let errors = window
        .import_questions_file(&gtk::gio::File::for_path(&bad))
        .expect_err("the invalid file must not import");
    assert_eq!(errors.len(), 3);
    assert!(
        !installed_path(&root).exists(),
        "the invalid file was written into the data dir"
    );
    assert_eq!(
        window.state().borrow().game_questions().len(),
        15,
        "the running game lost its questions"
    );
    assert!(
        widgets.welcome_feedback.get_visible(),
        "the errors were not shown"
    );
    assert!(widgets.welcome_feedback.has_css_class("error"));
    let text = widgets.welcome_feedback.text();
    assert!(
        text.starts_with("question 1: "),
        "the first error is not named: {text}"
    );
    assert!(
        text.ends_with("\nand 1 more"),
        "the remaining error count is missing: {text}"
    );
    assert!(
        !widgets.welcome_logo.get_visible(),
        "the logo should step aside for the feedback"
    );

    // 2. A valid file: copied exactly, bank reloaded, success line.
    let good = scratch_file(&root, "good.toml", VALID_TOML.as_bytes());
    let count = window
        .import_questions_file(&gtk::gio::File::for_path(&good))
        .expect("the valid file must import");
    assert_eq!(count, 2);
    assert_eq!(
        std::fs::read_to_string(installed_path(&root)).expect("the file was installed"),
        VALID_TOML,
        "the installed file does not match the picked one"
    );
    assert!(
        !installed_path(&root).with_extension("tmp").exists(),
        "the import left a temp file behind"
    );
    assert_eq!(
        widgets.welcome_feedback.text().as_str(),
        "Custom questions loaded: 2 questions."
    );
    assert!(widgets.welcome_feedback.has_css_class("success"));
    assert!(!widgets.welcome_feedback.has_css_class("error"));

    // A new game plays the imported set; the old running game keeps
    // its own questions.
    let fresh = MillionaireQuizWindow::new(&app);
    fresh.widgets().btn_start.emit_clicked();
    assert_eq!(
        fresh.state().borrow().game_questions().len(),
        2,
        "the new game does not play the imported set"
    );
    let mut imported: Vec<String> = fresh
        .state()
        .borrow()
        .game_questions()
        .iter()
        .map(|question| question.question.clone())
        .collect();
    imported.sort_unstable();
    let mut expected = vec![
        "Imported question one?".to_owned(),
        "Imported question two?".to_owned(),
    ];
    expected.sort_unstable();
    assert_eq!(
        imported, expected,
        "the new game does not play the imported questions"
    );
    assert_eq!(
        window.state().borrow().game_questions().len(),
        15,
        "the old running game lost its questions"
    );

    // 2b. A valid file with characters no font covers imports with an
    // amber warning: it still installs and plays.
    let no_font = scratch_file(&root, "no-font.toml", NO_FONT_TOML.as_bytes());
    let count = window
        .import_questions_file(&gtk::gio::File::for_path(&no_font))
        .expect("the file with uncovered characters must import");
    assert_eq!(count, 2);
    assert!(
        widgets.welcome_feedback.has_css_class("warning"),
        "the font warning was not shown"
    );
    assert!(
        !widgets.welcome_feedback.has_css_class("success"),
        "the font warning is not a plain success"
    );
    let text = widgets.welcome_feedback.text();
    assert!(
        text.contains("Custom questions loaded: 2 questions."),
        "the loaded count is missing: {text}"
    );
    assert!(
        text.contains("symbols"),
        "the warning does not name the uncovered characters: {text}"
    );
    assert_eq!(
        std::fs::read_to_string(installed_path(&root)).expect("the file was installed"),
        NO_FONT_TOML,
        "the warned file was not installed as written"
    );

    // The good file goes back in for the scenarios below.
    let count = window
        .import_questions_file(&gtk::gio::File::for_path(&good))
        .expect("the valid file must import again");
    assert_eq!(count, 2);
    assert!(
        widgets.welcome_feedback.has_css_class("success"),
        "the re-import is not a plain success"
    );

    // 3. Another invalid import leaves the installed file and the bank
    // untouched.
    let errors = fresh
        .import_questions_file(&gtk::gio::File::for_path(&bad))
        .expect_err("the invalid file must not import");
    assert_eq!(errors.len(), 3);
    assert_eq!(
        std::fs::read_to_string(installed_path(&root)).expect("the file is still there"),
        VALID_TOML,
        "the installed file was replaced by an invalid import"
    );
    let another = MillionaireQuizWindow::new(&app);
    another.widgets().btn_start.emit_clicked();
    assert_eq!(
        another.state().borrow().game_questions().len(),
        2,
        "the bank changed despite the failed import"
    );

    // 4. Unreadable picks report their own errors.
    let missing = root.join("missing.toml");
    let errors = fresh
        .import_questions_file(&gtk::gio::File::for_path(&missing))
        .expect_err("a missing file must not import");
    assert!(errors[0].contains("could not read"), "{}", errors[0]);
    let not_utf8 = scratch_file(&root, "binary.toml", &[0xFF, 0xFE, 0xFD]);
    let errors = fresh
        .import_questions_file(&gtk::gio::File::for_path(&not_utf8))
        .expect_err("a binary file must not import");
    assert!(errors[0].contains("not valid UTF-8"), "{}", errors[0]);

    // 5. A data-dir path that is a directory cannot be replaced; the
    // bank keeps its cached set even though the file is gone.
    std::fs::remove_file(installed_path(&root)).expect("could not remove the installed file");
    std::fs::create_dir_all(installed_path(&root)).expect("could not create the directory");
    let errors = fresh
        .import_questions_file(&gtk::gio::File::for_path(&good))
        .expect_err("a directory target must not import");
    assert!(errors[0].contains("could not replace"), "{}", errors[0]);
    assert!(
        !installed_path(&root).with_extension("tmp").exists(),
        "the failed import left a temp file behind"
    );
    let last = MillionaireQuizWindow::new(&app);
    last.widgets().btn_start.emit_clicked();
    assert_eq!(
        last.state().borrow().game_questions().len(),
        2,
        "the bank reloaded despite the failed import"
    );

    let _ = std::fs::remove_dir_all(&root);
}
