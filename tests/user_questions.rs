//! Integration test for the custom questions feature: a user file in
//! the data directory overrides the packaged question set.
//!
//! This lives in its own file so it runs in its own process: the
//! question bank is loaded lazily on the first game start (an import
//! can reload it — these tests do not), so the user file must be in
//! place before the first game starts.

use gtk::prelude::*;
use millionaire_quiz::window::{MillionaireQuizWindow, Phase};
use std::path::PathBuf;

/// Set an environment variable for the whole test run. Edition 2024
/// marks `std::env::set_var` unsafe (it is not thread-safe), but the
/// tests only call this from the `Once` in `init`, before GTK or any
/// other thread starts.
fn set_test_env<K: AsRef<std::ffi::OsStr>, V: AsRef<std::ffi::OsStr>>(name: K, value: V) {
    // SAFETY: only called from `INIT.call_once` (see `init`), so no
    // other thread has been created yet.
    unsafe { std::env::set_var(name, value) }
}

/// Point the user data dir at a scratch dir holding a custom
/// `questions.toml`, then initialize GTK. Returns the scratch dir so
/// the test can clean it up.
fn init() -> PathBuf {
    static INIT: std::sync::Once = std::sync::Once::new();
    let data_dir = std::env::temp_dir().join(format!(
        "millionaire-quiz-user-questions-{}",
        std::process::id()
    ));
    INIT.call_once(|| {
        set_test_env("XDG_DATA_HOME", &data_dir);
        // Same for the config dir: the tests read the currency
        // settings, and GTK reads its own settings.ini there. The
        // assertions pin the canonical £ texts, so the settings file
        // selects GBP.
        let config_dir = data_dir.join("config");
        set_test_env("XDG_CONFIG_HOME", &config_dir);
        let questions_dir = data_dir.join("io.github.angeloorru.millionaire-quiz");
        std::fs::create_dir_all(&questions_dir).expect("could not create the scratch data dir");
        std::fs::write(questions_dir.join("questions.toml"), CUSTOM_TOML)
            .expect("could not write the custom questions file");
        let settings_dir = config_dir.join("io.github.angeloorru.millionaire-quiz");
        std::fs::create_dir_all(&settings_dir).expect("could not create the scratch config dir");
        std::fs::write(settings_dir.join("settings.toml"), "currency = \"GBP\"\n")
            .expect("could not write the settings file");
        // Mute the sounds like the other test binaries.
        set_test_env("MILLIONAIRE_QUIZ_SILENT", "1");
        gtk::init().expect("failed to initialize GTK");
        adw::init().expect("failed to initialize Adwaita");
    });
    data_dir
}

const CUSTOM_TOML: &str = "\
[[questions]]
question = \"Custom question one?\"
answers = [\"one\", \"two\", \"three\", \"four\"]
correct_answer = \"B\"
lifeline_fifty_fifty_hide = [\"A\", \"D\"]
lifeline_call_answer = \"call a friend\"
lifeline_audience_answer = \"The audience has voted: A: 96% B: 1% C: 1% D: 2%\"

[[questions]]
question = \"Custom question two?\"
answers = [\"1\", \"2\", \"3\", \"4\"]
correct_answer = \"C\"
lifeline_fifty_fifty_hide = [\"A\", \"B\"]
lifeline_call_answer = \"call a friend\"
lifeline_audience_answer = \"The audience has voted: A: 96% B: 1% C: 1% D: 2%\"
";

/// A custom questions file in the user data dir is what the game
/// plays: the bank loads it before the packaged set, and the ladder
/// is the show's, shortened to the set. The file carries no prize
/// fields at all — the game assigns the ladder.
#[test]
fn a_user_questions_file_overrides_the_packaged_set() {
    let data_dir = init();
    let app = adw::Application::builder()
        .application_id("io.github.angeloorru.millionaire-quiz.test")
        .build();
    let _ = app.register(gtk::gio::Cancellable::NONE);

    let window = MillionaireQuizWindow::new(&app);
    window.widgets().btn_start.emit_clicked();

    let state = window.state().borrow();
    assert_eq!(
        state.phase(),
        Phase::Playing,
        "Start did not begin the game"
    );
    assert_eq!(
        state.game_questions().len(),
        2,
        "the custom set did not replace the 15-question packaged set"
    );
    // The game order is a shuffle, so only the set is pinned.
    let mut questions: Vec<&str> = state
        .game_questions()
        .iter()
        .map(|question| question.question.as_str())
        .collect();
    questions.sort_unstable();
    assert_eq!(
        questions,
        ["Custom question one?", "Custom question two?"],
        "the custom set did not replace the packaged set"
    );
    let money: Vec<String> = state
        .game_questions()
        .iter()
        .map(|question| question.money_earned_if_answered.clone())
        .collect();
    drop(state);

    let widgets = window.widgets();
    assert!(
        ["Custom question one?", "Custom question two?"]
            .contains(&widgets.lbl_question.text().as_str()),
        "the board shows a packaged question instead of a custom one"
    );
    let expected_answer_b = if widgets.lbl_question.text().as_str() == "Custom question one?" {
        "two"
    } else {
        "2"
    };
    assert_eq!(
        widgets.answer_labels[1].text().as_str(),
        expected_answer_b,
        "the board does not show the custom answers"
    );

    // The ladder is the show's bottom two rungs, the game's question
    // order reversed.
    let ladder = widgets.lbl_ladder.borrow();
    assert_eq!(ladder.len(), 2, "the ladder does not match the custom set");
    assert_eq!(ladder[0].text().as_str(), money[1].as_str());
    assert_eq!(ladder[1].text().as_str(), money[0].as_str());
    drop(ladder);

    window.close();
    std::fs::remove_dir_all(&data_dir).ok();
}
