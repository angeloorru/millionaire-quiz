//! Integration test for the custom questions feature: a user file in
//! the data directory overrides the packaged question set.
//!
//! This lives in its own file so it runs in its own process: the
//! question bank is loaded lazily on the first game start (an import
//! can reload it - these tests do not), so the user file must be in
//! place before the first game starts.

mod common;

use common::{APPLICATION_ID, ScratchDir, init_gtk, mute_sounds, set_test_env, test_app};
use gtk::prelude::*;
use millionaire_quiz::window::{MillionaireQuizWindow, Phase};

/// Point the user data dir at a scratch dir holding a custom
/// `questions.toml`, then initialize GTK. The scratch dir is removed
/// when the returned guard drops.
fn init() -> ScratchDir {
    static INIT: std::sync::Once = std::sync::Once::new();
    let root = ScratchDir::new("user-questions");
    INIT.call_once(|| {
        set_test_env("XDG_DATA_HOME", root.path());
        // Same for the config dir: the tests read the currency
        // settings, and GTK reads its own settings.ini there. The
        // assertions pin the canonical £ texts, so the settings file
        // selects GBP.
        let config_dir = root.path().join("config");
        set_test_env("XDG_CONFIG_HOME", &config_dir);
        let questions_dir = root.path().join(APPLICATION_ID);
        std::fs::create_dir_all(&questions_dir).expect("could not create the scratch data dir");
        std::fs::write(questions_dir.join("questions.toml"), CUSTOM_TOML)
            .expect("could not write the custom questions file");
        let settings_dir = config_dir.join(APPLICATION_ID);
        std::fs::create_dir_all(&settings_dir).expect("could not create the scratch config dir");
        std::fs::write(settings_dir.join("settings.toml"), "currency = \"GBP\"\n")
            .expect("could not write the settings file");
        // Mute the sounds like the other test binaries.
        mute_sounds();
        init_gtk();
    });
    root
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
/// fields at all - the game assigns the ladder.
#[test]
fn a_user_questions_file_overrides_the_packaged_set() {
    // Held for the whole test: the guard removes the scratch dir on
    // drop, so a failing assertion cannot leak stale files.
    let _scratch = init();
    let app = test_app();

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

    // An unlevelled file keeps the old behaviour: a verdict counts
    // the answer but records no tier, so the stats page's per-tier
    // section stays hidden.
    let correct = window.state().borrow().game_questions()[0].correct_index();
    window.reveal_verdict(correct);
    window.on_wrong_answer(); // ends the game, cancels the verdict timer
    let _ = gtk::prelude::WidgetExt::activate_action(&window, "win.statistics", None);
    assert!(
        !widgets.stats.tier_section.get_visible(),
        "an unlevelled question recorded a tier"
    );
    let stats_file = scratch_path().join(APPLICATION_ID).join("stats.toml");
    let saved = std::fs::read_to_string(&stats_file).expect("the stats file exists");
    assert!(
        saved.contains("answers_total = 1"),
        "the verdict did not count the answer: {saved}"
    );
    assert!(
        !saved.contains("tier_correct"),
        "an unlevelled question recorded a tier: {saved}"
    );

    window.close();
}

/// The scratch root the running test's environment points at.
fn scratch_path() -> std::path::PathBuf {
    std::env::var_os("XDG_DATA_HOME")
        .map(std::path::PathBuf::from)
        .expect("the test environment sets XDG_DATA_HOME")
}
