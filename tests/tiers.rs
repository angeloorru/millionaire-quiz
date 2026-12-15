//! Integration test for the difficulty tiers in a custom questions
//! file: a levelled file plays the ladder's tier blocks, the verdicts
//! record per-tier statistics, and the per-tier cycle keeps the next
//! game fresh.
//!
//! This lives in its own file so it runs in its own process: the
//! question bank is loaded lazily on the first game start, so the
//! custom file must be in place before the first game starts.

mod common;

use common::{APPLICATION_ID, ScratchDir, init_gtk, mute_sounds, set_test_env, test_app};
use gtk::prelude::*;
use millionaire_quiz::window::{MillionaireQuizWindow, Phase};

/// The custom bank: five easy, five medium, five hard and four genius
/// questions, so every block has its quota but none has a full second
/// game's worth.
fn custom_toml() -> String {
    let spec = [("easy", 5), ("medium", 5), ("hard", 5), ("genius", 4)];
    let mut file = String::new();
    for (level, count) in spec {
        for index in 0..count {
            file.push_str(&format!(
                "[[questions]]\n\
                 question = \"{level} question {index}?\"\n\
                 answers = [\"{level} one\", \"{level} two\", \"{level} three\", \"{level} four\"]\n\
                 correct_answer = \"A\"\n\
                 level = \"{level}\"\n\
                 lifeline_fifty_fifty_hide = [\"B\", \"C\"]\n\
                 lifeline_call_answer = \"I would say {level} one.\"\n\
                 lifeline_audience_answer = \"The audience has voted: A: 90% B: 4% C: 3% D: 3%\"\n\n"
            ));
        }
    }
    file
}

/// Point the user data dir at a scratch dir holding the levelled
/// `questions.toml`, then initialize GTK. The scratch dir is removed
/// when the returned guard drops.
fn init() -> ScratchDir {
    static INIT: std::sync::Once = std::sync::Once::new();
    let root = ScratchDir::new("tiers");
    INIT.call_once(|| {
        set_test_env("XDG_DATA_HOME", root.path());
        let config_dir = root.path().join("config");
        set_test_env("XDG_CONFIG_HOME", &config_dir);
        let questions_dir = root.path().join(APPLICATION_ID);
        std::fs::create_dir_all(&questions_dir).expect("could not create the scratch data dir");
        std::fs::write(questions_dir.join("questions.toml"), custom_toml())
            .expect("could not write the levelled questions file");
        let settings_dir = config_dir.join(APPLICATION_ID);
        std::fs::create_dir_all(&settings_dir).expect("could not create the scratch config dir");
        std::fs::write(settings_dir.join("settings.toml"), "currency = \"GBP\"\n")
            .expect("could not write the settings file");
        mute_sounds();
        init_gtk();
    });
    root
}

/// The expected ladder blocks: rungs 1-4 easy, 5-8 medium, 9-12 hard,
/// 13-15 genius.
const BLOCKS: [&str; 15] = [
    "easy", "easy", "easy", "easy", "medium", "medium", "medium", "medium", "hard", "hard", "hard",
    "hard", "genius", "genius", "genius",
];

#[test]
fn a_levelled_custom_file_plays_the_tier_blocks_and_records_tiers() {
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
    let game = state.game_questions().to_vec();
    drop(state);

    // The game plays the ladder's blocks, every rung from the file's
    // own tier.
    assert_eq!(game.len(), 15, "the game does not play a full fifteen");
    let levels: Vec<&str> = game
        .iter()
        .map(|question| question.level.as_deref().expect("the file is levelled"))
        .collect();
    assert_eq!(levels, BLOCKS, "the game does not climb the tier blocks");
    let names: std::collections::HashSet<&str> = game
        .iter()
        .map(|question| question.question.as_str())
        .collect();
    assert_eq!(names.len(), 15, "a question plays twice in one game");

    // A correct answer on rung 1 records the easy tier.
    let correct = game[0].correct_index();
    window.reveal_verdict(correct);
    window.on_wrong_answer(); // ends the game, cancels the verdict timer

    let widgets = window.widgets();
    let _ = gtk::prelude::WidgetExt::activate_action(&window, "win.statistics", None);
    assert!(
        widgets.stats.tier_section.get_visible(),
        "the tier section stays hidden after a levelled answer"
    );
    assert_eq!(
        widgets.stats.tier_texts(),
        ["Easy", "1 of 1, 100%"],
        "the tier strip does not show the answered question's tier"
    );
    let stats_file = std::env::var_os("XDG_DATA_HOME")
        .map(std::path::PathBuf::from)
        .expect("the test environment sets XDG_DATA_HOME")
        .join(APPLICATION_ID)
        .join("stats.toml");
    let saved = std::fs::read_to_string(&stats_file).expect("the stats file exists");
    assert!(
        saved.contains("[tier_correct]"),
        "the tier table is missing: {saved}"
    );
    assert!(saved.contains("easy"), "the easy tier is missing: {saved}");

    // The stats Start begins a fresh game: the blocks climb again and
    // no question plays twice within it, even though the smaller
    // tiers restart their cycles.
    widgets.stats.btn_start.emit_clicked();
    let state = window.state().borrow();
    assert_eq!(state.phase(), Phase::Playing);
    let second = state.game_questions().to_vec();
    drop(state);
    let levels: Vec<&str> = second
        .iter()
        .map(|question| question.level.as_deref().expect("the file is levelled"))
        .collect();
    assert_eq!(levels, BLOCKS, "the second game does not climb the blocks");
    let names: std::collections::HashSet<&str> = second
        .iter()
        .map(|question| question.question.as_str())
        .collect();
    assert_eq!(
        names.len(),
        15,
        "the second game repeats a question within itself"
    );

    window.close();
}
