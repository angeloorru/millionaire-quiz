//! Integration test for the currency localisation: a user questions
//! file written with mixed currency symbols is shown in the selected
//! currency, end to end.
//!
//! This lives in its own file so it runs in its own process: the
//! question bank is loaded lazily on the first game start (an import
//! can reload it - these tests do not), so the questions and the
//! settings must be in place before the first game starts.

use gtk::prelude::*;
use millionaire_quiz::questions::format_audience_answer;
use millionaire_quiz::window::{Currency, MillionaireQuizWindow, Phase};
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

/// Point the data and config dirs at scratch dirs holding a custom
/// `questions.toml` with mixed currency symbols and a settings file
/// selecting euros, then initialize GTK. Returns the scratch root so
/// the test can clean it up.
fn init() -> PathBuf {
    static INIT: std::sync::Once = std::sync::Once::new();
    let root = std::env::temp_dir().join(format!(
        "millionaire-quiz-localisation-{}",
        std::process::id()
    ));
    INIT.call_once(|| {
        set_test_env("XDG_DATA_HOME", root.join("data"));
        set_test_env("XDG_CONFIG_HOME", root.join("config"));
        let data_dir = root
            .join("data")
            .join("io.github.angeloorru.millionaire-quiz");
        std::fs::create_dir_all(&data_dir).expect("could not create the scratch data dir");
        std::fs::write(data_dir.join("questions.toml"), CUSTOM_TOML)
            .expect("could not write the custom questions file");
        let config_dir = root
            .join("config")
            .join("io.github.angeloorru.millionaire-quiz");
        std::fs::create_dir_all(&config_dir).expect("could not create the scratch config dir");
        std::fs::write(config_dir.join("settings.toml"), "currency = \"EUR\"\n")
            .expect("could not write the settings file");
        // Mute the sounds like the other test binaries.
        set_test_env("MILLIONAIRE_QUIZ_SILENT", "1");
        gtk::init().expect("failed to initialize GTK");
        adw::init().expect("failed to initialize Adwaita");
    });
    root
}

/// The settings file the game reads.
fn settings_path(root: &Path) -> PathBuf {
    root.join("config")
        .join("io.github.angeloorru.millionaire-quiz")
        .join("settings.toml")
}

/// Two questions written with a mix of currency symbols in their
/// texts (the file has no prize fields at all - the game assigns the
/// ladder). One answer carries an unsupported symbol. Whatever the
/// selected currency, every supported symbol must follow it and the
/// ¥ must stay as written.
const CUSTOM_TOML: &str = "\
[[questions]]
question = \"Which of these costs £100?\"
answers = [\"£100\", \"$200\", \"€300\", \"400\"]
correct_answer = \"A\"
lifeline_fifty_fifty_hide = [\"C\", \"D\"]
lifeline_call_answer = \"I am sure it is £100.\"
lifeline_audience_answer = \"The audience bets $100: A: 100% B: 0% C: 0% D: 0%\"

[[questions]]
question = \"Which prize is the biggest: €1,000 or $2,000?\"
answers = [\"€1,000\", \"$2,000\", \"£500\", \"¥3,000\"]
correct_answer = \"B\"
lifeline_fifty_fifty_hide = [\"C\", \"D\"]
lifeline_call_answer = \"Go with €2,000.\"
lifeline_audience_answer = \"The audience votes for $2,000: A: 0% B: 100% C: 0% D: 0%\"
";

/// The whole question data - question, answers, lifelines and prizes —
/// is shown in the selected currency, whichever of the supported
/// symbols the file uses, and the user's file is never rewritten.
#[test]
fn question_data_is_shown_in_the_selected_currency() {
    let root = init();
    let app = adw::Application::builder()
        .application_id("io.github.angeloorru.millionaire-quiz.test")
        .build();
    let _ = app.register(gtk::gio::Cancellable::NONE);

    // Euros, as saved: the file's £, € and $ all become €. The game
    // order is a shuffle, so every expectation comes from the game's
    // own question list.
    let window = MillionaireQuizWindow::new(&app);
    let widgets = window.widgets();
    assert!(
        widgets.currency_buttons[1].has_css_class("current"),
        "the window does not open in the saved euros"
    );
    widgets.btn_start.emit_clicked();
    let swap = |text: &str| Currency::Eur.swap(text);
    let gq = window.state().borrow().game_questions().to_vec();
    let current = &gq[0];
    let second = &gq[1];

    assert_eq!(
        widgets.lbl_question.text().as_str(),
        swap(&current.question)
    );
    for (label, answer) in widgets.answer_labels.iter().zip(&current.answers) {
        assert_eq!(label.text().as_str(), swap(answer));
    }
    assert_eq!(widgets.lbl_money.text().as_str(), "€0");
    let ladder = widgets.lbl_ladder.borrow();
    assert_eq!(ladder.len(), 2, "the ladder does not match the custom set");
    assert_eq!(
        ladder[0].text().as_str(),
        swap(&second.money_earned_if_answered)
    );
    assert_eq!(
        ladder[1].text().as_str(),
        swap(&current.money_earned_if_answered)
    );
    drop(ladder);

    // The lifeline texts swap too, and the one-line audience answer is
    // split into one entry per line.
    window.use_call_lifeline();
    assert_eq!(
        widgets.lbl_lifeline_answer.text().as_str(),
        swap(&current.lifeline_call_answer)
    );
    window.use_audience_lifeline();
    assert_eq!(
        widgets.lbl_lifeline_answer.text().as_str(),
        swap(&format_audience_answer(&current.lifeline_audience_answer))
    );

    // The second question: the unsupported ¥ stays as written,
    // whichever of the two questions it is.
    window.on_correct_answer();
    assert_eq!(widgets.lbl_question.text().as_str(), swap(&second.question));
    assert_eq!(
        widgets.answer_labels[2].text().as_str(),
        swap(&second.answers[2])
    );
    let expected_d = if second.question.contains("€1,000") {
        "¥3,000"
    } else {
        "400"
    };
    assert_eq!(
        widgets.answer_labels[3].text().as_str(),
        expected_d,
        "unsupported symbols are the file author's text"
    );

    // Win after the last question: the win message is in euros.
    window.on_correct_answer();
    assert_eq!(window.state().borrow().phase(), Phase::Won);
    let win = widgets.won.message.text();
    assert!(win.contains(&swap(&second.money_earned_if_answered)));
    assert!(!win.contains('£'));
    assert!(!win.contains('$'));

    // The end messages follow the currency too.
    let window = MillionaireQuizWindow::new(&app);
    window.widgets().btn_start.emit_clicked();
    window.on_wrong_answer();
    assert_eq!(
        window.widgets().lost.message.text().as_str(),
        "Game over. You leave with €0."
    );

    let window = MillionaireQuizWindow::new(&app);
    window.widgets().btn_start.emit_clicked();
    window.walk_away();
    assert_eq!(
        window.widgets().walked_away.message.text().as_str(),
        "You walk away with €0."
    );

    // The user's file was never rewritten: still the exact mixed text.
    let path = root
        .join("data")
        .join("io.github.angeloorru.millionaire-quiz")
        .join("questions.toml");
    assert_eq!(
        std::fs::read_to_string(&path).expect("the user file is still there"),
        CUSTOM_TOML,
        "the user's questions file was modified"
    );

    // The same file shows any other selected currency: the file is not
    // written in any one currency, the selection wins.
    std::fs::write(settings_path(&root), "currency = \"USD\"\n")
        .expect("could not write the settings file");
    let window = MillionaireQuizWindow::new(&app);
    let widgets = window.widgets();
    assert!(widgets.currency_buttons[2].has_css_class("current"));
    widgets.btn_start.emit_clicked();
    let swap_usd = |text: &str| Currency::Usd.swap(text);
    let gq = window.state().borrow().game_questions().to_vec();
    assert_eq!(
        widgets.lbl_question.text().as_str(),
        swap_usd(&gq[0].question)
    );
    let ladder = widgets.lbl_ladder.borrow();
    assert_eq!(
        ladder[0].text().as_str(),
        swap_usd(&gq[1].money_earned_if_answered)
    );
    assert_eq!(
        ladder[1].text().as_str(),
        swap_usd(&gq[0].money_earned_if_answered)
    );
    drop(ladder);

    std::fs::write(settings_path(&root), "currency = \"GBP\"\n")
        .expect("could not write the settings file");
    let window = MillionaireQuizWindow::new(&app);
    let widgets = window.widgets();
    assert!(widgets.currency_buttons[0].has_css_class("current"));
    widgets.btn_start.emit_clicked();
    let swap_gbp = |text: &str| Currency::Gbp.swap(text);
    let gq = window.state().borrow().game_questions().to_vec();
    assert_eq!(
        widgets.lbl_question.text().as_str(),
        swap_gbp(&gq[0].question)
    );
    let ladder = widgets.lbl_ladder.borrow();
    assert_eq!(
        ladder[0].text().as_str(),
        swap_gbp(&gq[1].money_earned_if_answered)
    );
    assert_eq!(
        ladder[1].text().as_str(),
        swap_gbp(&gq[0].money_earned_if_answered)
    );
    drop(ladder);

    let _ = std::fs::remove_dir_all(&root);
}
