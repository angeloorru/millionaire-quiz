//! The core game flow: currencies, the welcome screen, starting,
//! answering, walking away, lifelines and the How to Play suspension.

mod common;
use gtk::prelude::*;

use common::{
    GBP_SETTINGS, SCENARIO_FAILURES, expect_playing, init, remove_settings, run_scenario,
    settings_path, silent_run, started_game, test_app, wait_until, write_settings,
};
use millionaire_quiz::questions::{
    GAME_QUESTION_COUNT, embedded_questions, format_audience_answer,
};
use millionaire_quiz::window::{
    CORRECT_CLASSES, FeedbackKind, INCORRECT_CLASSES, MillionaireQuizWindow, Phase, answer_letter,
};
use std::time::{Duration, Instant};

#[test]
fn gameplay_flow_scenarios() {
    // Held for the whole test: the guard removes the scratch dir on
    // drop, so a failing run leaves nothing behind.
    let _scratch = init("gameplay-flow");
    let app = test_app();

    run_scenario(
        &app,
        "default_currency_is_usd_without_a_settings_file",
        default_currency_is_usd_without_a_settings_file,
    );
    run_scenario(
        &app,
        "invalid_settings_file_falls_back_to_usd",
        invalid_settings_file_falls_back_to_usd,
    );
    run_scenario(
        &app,
        "welcome_selector_switches_currency_and_persists",
        welcome_selector_switches_currency_and_persists,
    );
    run_scenario(
        &app,
        "how_to_play_documents_currency_and_file_rules",
        how_to_play_documents_currency_and_file_rules,
    );
    run_scenario(
        &app,
        "questions_file_button_locks_and_feedback_swaps",
        questions_file_button_locks_and_feedback_swaps,
    );
    run_scenario(
        &app,
        "welcome_screen_shows_before_start",
        welcome_screen_shows_before_start,
    );
    run_scenario(
        &app,
        "welcome_panel_fits_the_window_at_any_size",
        welcome_panel_fits_the_window_at_any_size,
    );
    run_scenario(
        &app,
        "fifty_fifty_hides_exactly_two_wrong_answers",
        fifty_fifty_hides_exactly_two_wrong_answers,
    );
    run_scenario(
        &app,
        "correct_answer_advances_to_next_question",
        correct_answer_advances_to_next_question,
    );
    run_scenario(
        &app,
        "play_again_restores_the_board",
        play_again_restores_the_board,
    );
    run_scenario(
        &app,
        "wrong_answer_pays_the_highest_cleared_haven",
        wrong_answer_pays_the_highest_cleared_haven,
    );
    run_scenario(&app, "last_correct_answer_wins", last_correct_answer_wins);
    run_scenario(
        &app,
        "ladder_lists_the_fifteen_rungs_with_the_show_prizes",
        ladder_lists_the_fifteen_rungs_with_the_show_prizes,
    );
    run_scenario(
        &app,
        "each_game_draws_a_fresh_question_order",
        each_game_draws_a_fresh_question_order,
    );
    run_scenario(
        &app,
        "walking_away_keeps_the_last_correct_prize",
        walking_away_keeps_the_last_correct_prize,
    );
    run_scenario(
        &app,
        "walking_away_on_the_first_question_pays_nothing",
        walking_away_on_the_first_question_pays_nothing,
    );
    run_scenario(
        &app,
        "walking_away_is_ignored_while_the_game_is_locked",
        walking_away_is_ignored_while_the_game_is_locked,
    );
    run_scenario(
        &app,
        "walking_away_before_the_final_question_keeps_500_000",
        walking_away_before_the_final_question_keeps_500_000,
    );
    run_scenario(
        &app,
        "walking_away_after_an_answered_question_is_safe",
        walking_away_after_an_answered_question_is_safe,
    );
    run_scenario(
        &app,
        "game_is_locked_until_verdict_is_revealed",
        game_is_locked_until_verdict_is_revealed,
    );
    run_scenario(
        &app,
        "call_and_audience_lifelines_show_their_text",
        call_and_audience_lifelines_show_their_text,
    );
    run_scenario(
        &app,
        "button_clicks_play_the_click_sound",
        button_clicks_play_the_click_sound,
    );
    run_scenario(
        &app,
        "answer_flow_runs_with_real_timers",
        answer_flow_runs_with_real_timers,
    );
    run_scenario(
        &app,
        "wrong_answer_flow_runs_with_real_timers",
        wrong_answer_flow_runs_with_real_timers,
    );
    run_scenario(
        &app,
        "money_ladder_highlights_the_current_question",
        money_ladder_highlights_the_current_question,
    );
    run_scenario(
        &app,
        "how_to_play_shows_the_rules_over_the_running_game",
        how_to_play_shows_the_rules_over_the_running_game,
    );
    run_scenario(
        &app,
        "continuing_after_how_to_play_keeps_the_board",
        continuing_after_how_to_play_keeps_the_board,
    );
    run_scenario(
        &app,
        "continuing_after_how_to_play_keeps_the_current_question",
        continuing_after_how_to_play_keeps_the_current_question,
    );
    run_scenario(
        &app,
        "a_verdict_pending_during_how_to_play_resolves_after_continue",
        a_verdict_pending_during_how_to_play_resolves_after_continue,
    );
    run_scenario(
        &app,
        "how_to_play_after_the_game_ends_starts_a_new_game",
        how_to_play_after_the_game_ends_starts_a_new_game,
    );
    run_scenario(
        &app,
        "the_board_controls_are_keyboard_focusable",
        the_board_controls_are_keyboard_focusable,
    );
    run_scenario(&app, "activate_sets_up_the_game", activate_sets_up_the_game);
    run_scenario(&app, "build_app_wires_the_actions", |_| {
        build_app_wires_the_actions()
    });
    // Report every failed scenario once, after the whole suite has
    // run: the failures were caught and recorded by `run_scenario`, so
    // one broken scenario cannot hide the rest.
    let failures = SCENARIO_FAILURES.with(|failures| std::mem::take(&mut *failures.borrow_mut()));
    assert!(
        failures.is_empty(),
        "{} scenario(s) failed:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// Without a settings file the game shows dollars, the fallback
/// currency, everywhere.
fn default_currency_is_usd_without_a_settings_file(app: &adw::Application) {
    remove_settings();
    let window = MillionaireQuizWindow::new(app);
    let widgets = window.widgets();

    let rules = widgets.welcome_rules.text();
    assert!(
        rules.contains("$1 million"),
        "rules should be in dollars: {rules}"
    );
    assert!(
        !rules.contains('£'),
        "rules should not show pounds: {rules}"
    );
    assert_eq!(widgets.lbl_money.text().as_str(), "$0");
    assert_eq!(
        widgets.walked_away.message.text().as_str(),
        "You walk away with $0."
    );
    assert!(
        widgets.currency_buttons[2].has_css_class("current"),
        "the dollar button is active"
    );
    assert!(
        !widgets.currency_buttons[0].has_css_class("current"),
        "the pound button is not active"
    );

    widgets.btn_start.emit_clicked();
    // The ladder is the game's constant: the shuffle picks the
    // questions, the ladder stays the show's.
    let ladder = widgets.lbl_ladder.borrow();
    assert_eq!(ladder[0].text().as_str(), "$1,000,000");
    drop(ladder);
    assert_eq!(widgets.lbl_money.text().as_str(), "$0");

    write_settings(GBP_SETTINGS);
}

/// A settings file the game cannot parse falls back to dollars (with a
/// warning).
fn invalid_settings_file_falls_back_to_usd(app: &adw::Application) {
    write_settings("currency = \"YEN\"\n");
    let window = MillionaireQuizWindow::new(app);
    let widgets = window.widgets();

    assert!(widgets.welcome_rules.text().contains("$1 million"));
    assert!(
        widgets.currency_buttons[2].has_css_class("current"),
        "the dollar button is active"
    );

    write_settings(GBP_SETTINGS);
}

/// The welcome selector changes the currency everywhere, persists the
/// choice for the next window, and locks while a game runs.
fn welcome_selector_switches_currency_and_persists(app: &adw::Application) {
    write_settings(GBP_SETTINGS);
    let window = MillionaireQuizWindow::new(app);
    let widgets = window.widgets();

    // Clicking the already active currency is a no-op.
    widgets.currency_buttons[0].emit_clicked();
    assert!(widgets.currency_buttons[0].has_css_class("current"));

    // Switch to euros: the welcome texts, the counter and the
    // walked-away fallback follow, and the choice is persisted.
    widgets.currency_buttons[1].emit_clicked();
    assert!(widgets.welcome_rules.text().contains("€1 million"));
    assert!(
        !widgets.welcome_rules.text().contains('£'),
        "the rules still show pounds"
    );
    assert_eq!(widgets.lbl_money.text().as_str(), "€0");
    assert_eq!(
        widgets.walked_away.message.text().as_str(),
        "You walk away with €0."
    );
    assert!(widgets.currency_buttons[1].has_css_class("current"));
    assert!(
        !widgets.currency_buttons[0].has_css_class("current"),
        "the pound button is still active"
    );
    let saved = std::fs::read_to_string(settings_path()).expect("the settings file exists");
    assert!(saved.contains("EUR"), "the choice was not saved: {saved}");

    // A new window opens in the saved currency.
    let window = MillionaireQuizWindow::new(app);
    let widgets = window.widgets();
    assert!(
        widgets.currency_buttons[1].has_css_class("current"),
        "the new window does not restore the euros"
    );
    widgets.btn_start.emit_clicked();
    // The ladder is the game's constant; the shuffle picks the
    // questions.
    assert_eq!(widgets.lbl_ladder.borrow()[0].text().as_str(), "€1,000,000");
    assert!(
        !widgets.currency_buttons[1].is_sensitive(),
        "the selector is not locked during the game"
    );

    // Mid-game the How to Play page reuses the welcome screen; the
    // selector stays locked while the game is suspended, and Continue
    // returns to the board.
    let _ = gtk::prelude::WidgetExt::activate_action(&window, "win.how-to-play", None);
    assert_eq!(window.state().borrow().phase(), Phase::Playing);
    assert!(
        !widgets.currency_buttons[1].is_sensitive(),
        "the selector is not locked on the suspended rules page"
    );
    widgets.btn_start.emit_clicked();
    assert_eq!(window.state().borrow().phase(), Phase::Playing);

    // The prizes follow the currency through the game.
    window.on_correct_answer();
    assert_eq!(widgets.lbl_money.text().as_str(), "€100");
    window.on_wrong_answer();
    assert_eq!(
        widgets.lost.message.text().as_str(),
        "Game over. You leave with €0."
    );
    assert!(
        widgets.currency_buttons[1].is_sensitive(),
        "the selector does not unlock on the lost screen"
    );

    write_settings(GBP_SETTINGS);
}

/// The burger menu's How to Play entry adds notes about the currency
/// choice and the questions file to the rules page; the plain start
/// page stays clean, and leaving the rules page drops the notes again.
fn how_to_play_documents_currency_and_file_rules(app: &adw::Application) {
    let window = MillionaireQuizWindow::new(app);
    let widgets = window.widgets();

    // The burger menu offers the repository link (not activated here:
    // it would launch the default browser).
    assert!(
        window.has_action("project-repository"),
        "the repository action is missing from the menu"
    );

    assert!(
        !widgets.welcome_details.get_visible(),
        "the start page shows the How to Play notes"
    );

    let _ = gtk::prelude::WidgetExt::activate_action(&window, "win.how-to-play", None);
    assert!(
        widgets.welcome_details.get_visible(),
        "the How to Play entry hides the notes"
    );
    assert!(
        !widgets.welcome_logo.get_visible(),
        "the logo should step aside for the notes"
    );
    let details = widgets.welcome_details.text();
    assert!(
        details.contains("falls back to dollars"),
        "the notes do not explain the fallbacks: {details}"
    );

    // Starting a game drops the notes and brings the logo back.
    widgets.btn_start.emit_clicked();
    assert!(
        !widgets.welcome_details.get_visible(),
        "the notes follow into the game"
    );
    assert!(
        widgets.welcome_logo.get_visible(),
        "the logo does not come back after the notes"
    );

    // Mid-game the How to Play entry shows them again; Continue
    // hides them.
    let _ = gtk::prelude::WidgetExt::activate_action(&window, "win.how-to-play", None);
    assert!(widgets.welcome_details.get_visible());
    widgets.btn_start.emit_clicked();
    assert!(
        !widgets.welcome_details.get_visible(),
        "the notes stay after Continue"
    );
}

/// The questions-file import belongs to the welcome screen: its button
/// locks with the currency selector during a game, and its feedback
/// shares the How to Play notes' slot.
fn questions_file_button_locks_and_feedback_swaps(app: &adw::Application) {
    let window = MillionaireQuizWindow::new(app);
    let widgets = window.widgets();

    // The button is sensitive on the welcome screen; no feedback yet.
    assert!(widgets.btn_questions_file.is_sensitive());
    assert!(!widgets.welcome_feedback.get_visible());

    // An import result fills the slot: the notes and the logo step
    // aside, and the classes swap between the outcomes.
    widgets.show_feedback(
        "Custom questions loaded: 2 questions.",
        FeedbackKind::Success,
    );
    assert!(widgets.welcome_feedback.get_visible());
    assert!(widgets.welcome_feedback.has_css_class("success"));
    assert!(!widgets.welcome_details.get_visible());
    assert!(!widgets.welcome_logo.get_visible());
    widgets.show_feedback("question 0: something is wrong", FeedbackKind::Error);
    assert!(widgets.welcome_feedback.has_css_class("error"));
    assert!(
        !widgets.welcome_feedback.has_css_class("success"),
        "the success class survives an error"
    );
    widgets.clear_feedback();
    assert!(!widgets.welcome_feedback.get_visible());
    assert!(widgets.welcome_logo.get_visible());

    // The How to Play notes replace the feedback and vice versa.
    widgets.show_feedback("question 0: something is wrong", FeedbackKind::Error);
    let _ = gtk::prelude::WidgetExt::activate_action(&window, "win.how-to-play", None);
    assert!(widgets.welcome_details.get_visible());
    assert!(!widgets.welcome_feedback.get_visible());
    assert!(!widgets.welcome_logo.get_visible());

    // Starting a game locks the import button with the currency
    // selector; the end screens unlock both again.
    widgets.btn_start.emit_clicked();
    assert!(!widgets.btn_questions_file.is_sensitive());
    assert!(!widgets.currency_buttons[0].is_sensitive());
    window.on_wrong_answer();
    assert_eq!(window.state().borrow().phase(), Phase::Lost);
    assert!(widgets.btn_questions_file.is_sensitive());
    assert!(widgets.currency_buttons[0].is_sensitive());
}

/// A fresh window opens on the welcome screen, with no question shown
/// until Start is pressed.
fn welcome_screen_shows_before_start(app: &adw::Application) {
    let window = MillionaireQuizWindow::new(app);
    let widgets = window.widgets();

    assert_eq!(window.state().borrow().phase(), Phase::Welcome);
    assert_eq!(
        widgets
            .stack
            .visible_child_name()
            .expect("the stack has a visible child")
            .as_str(),
        "welcome"
    );
    assert!(widgets.lbl_question.text().is_empty());
    assert!(window.state().borrow().game_questions().is_empty());
    assert!(
        widgets.lbl_ladder.borrow().is_empty(),
        "the ladder is filled before the game starts"
    );
}

/// The welcome panel was sized to fit the design board and scales
/// with the window like the board, so it never overflows the window:
/// a taller rules panel once pushed its top edge into the header bar
/// at the default size.
fn welcome_panel_fits_the_window_at_any_size(app: &adw::Application) {
    // activate() loads the stylesheet, so the panel measures with its
    // real paddings and fonts.
    let window = millionaire_quiz::activate(app);
    let widgets = window.widgets();

    // At design scale the panel is comfortably inside the design
    // board height.
    let (_, natural, _, _) = widgets
        .welcome_panel
        .measure(gtk::Orientation::Vertical, -1);
    assert!(
        natural <= 673,
        "welcome panel is taller than the board at design scale ({natural} > 673)"
    );

    // The How to Play notes replace the logo row; the panel must fit
    // the board in that shape too.
    widgets.set_details_visible(true);
    let (_, natural, _, _) = widgets
        .welcome_panel
        .measure(gtk::Orientation::Vertical, -1);
    assert!(
        natural <= 673,
        "welcome panel with the How to Play notes is taller than the board ({natural} > 673)"
    );
    widgets.set_details_visible(false);

    // The import feedback shares the notes' slot; the panel must fit
    // with it too, and clearing it brings the logo back.
    widgets.show_feedback(
        "question 1: the question text is longer than 406 characters\n\
         question 2: answer C is longer than 38 characters\n\
         and 3 more",
        FeedbackKind::Error,
    );
    let (_, natural, _, _) = widgets
        .welcome_panel
        .measure(gtk::Orientation::Vertical, -1);
    assert!(
        natural <= 673,
        "welcome panel with the import feedback is taller than the board ({natural} > 673)"
    );
    widgets.clear_feedback();
    assert!(
        widgets.welcome_logo.get_visible(),
        "the logo does not come back after the feedback"
    );

    let fits = |window: &MillionaireQuizWindow| {
        let widgets = window.widgets();
        let alloc = widgets.welcome_panel.allocation();
        alloc.y() >= 0
            && alloc.y() + alloc.height() <= widgets.stack.height()
            && alloc.x() + alloc.width() <= widgets.stack.width()
    };

    // At the default window size the panel stays inside the stack.
    window.present();
    assert!(
        wait_until(Instant::now() + Duration::from_secs(5), || window.width()
            > 0),
        "window was not allocated"
    );
    wait_until(Instant::now() + Duration::from_millis(300), || false);
    assert!(fits(&window), "panel does not fit the default window");
    window.close();

    // A snapped window rescales the panel down instead of clipping it.
    let window = millionaire_quiz::activate(app);
    window.set_default_size(600, 700);
    window.present();
    assert!(
        wait_until(Instant::now() + Duration::from_secs(5), || {
            window.width() > 0 && window.width() < 700
        }),
        "snapped window was not allocated"
    );
    wait_until(Instant::now() + Duration::from_millis(300), || false);
    assert!(fits(&window), "panel does not fit the snapped window");
    window.close();
}

fn fifty_fifty_hides_exactly_two_wrong_answers(app: &adw::Application) {
    let window = started_game(app);
    let widgets = window.widgets();
    let gq = window.state().borrow().game_questions().to_vec();

    for (question_index, question) in gq.iter().enumerate() {
        // Reset the UI to a fresh state for this question.
        for button in &widgets.answer_buttons {
            button.set_visible(true);
        }
        widgets.btn_fifty_fifty.set_visible(true);
        window
            .state()
            .borrow_mut()
            .set_current_question(question_index);

        widgets.btn_fifty_fifty.emit_clicked();

        let mut hidden = Vec::new();
        for (index, button) in widgets.answer_buttons.iter().enumerate() {
            let letter = answer_letter(index);
            // The local `visible` property is what the game toggles;
            // `is_visible()` is ancestor-aware and false while the
            // window itself is not shown.
            if !button.get_visible() {
                hidden.push(letter);
            }
            if letter == question.correct_answer {
                assert!(
                    button.get_visible(),
                    "50/50 hid the correct answer on question {question_index}"
                );
            }
        }

        assert_eq!(
            hidden.len(),
            2,
            "50/50 did not hide exactly two answers on question {question_index}"
        );
        let mut expected = question.lifeline_fifty_fifty_hide.to_vec();
        expected.sort_unstable();
        hidden.sort_unstable();
        assert_eq!(
            hidden, expected,
            "50/50 hid the wrong answers on question {question_index}"
        );
        assert!(
            !widgets.btn_fifty_fifty.get_visible(),
            "the 50/50 lifeline stayed visible on question {question_index}"
        );
    }
}

/// The timer chain only delays these handlers, so calling them
/// directly exercises the same state transitions synchronously.
fn correct_answer_advances_to_next_question(app: &adw::Application) {
    let window = started_game(app);
    let widgets = window.widgets();
    let gq = window.state().borrow().game_questions().to_vec();

    window.on_correct_answer();

    let state = window.state().borrow();
    assert_eq!(state.current_question(), 1);
    assert!(
        !state.is_locked(),
        "game stays locked after a correct answer"
    );
    drop(state);

    assert_eq!(
        widgets.lbl_money.text().as_str(),
        gq[0].money_earned_if_answered.as_str()
    );
    assert_eq!(
        widgets.lbl_question.text().as_str(),
        gq[1].question.as_str()
    );
    assert_eq!(widgets.answer_labels[2].text().as_str(), gq[1].answers[2]);

    for (index, button) in widgets.answer_buttons.iter().enumerate() {
        assert!(
            !button.has_css_class(CORRECT_CLASSES[index]),
            "highlight not cleared"
        );
        assert!(
            !button.has_css_class(INCORRECT_CLASSES[index]),
            "highlight not cleared"
        );
        assert!(button.get_visible(), "answer button hidden after advancing");
    }
    assert!(
        !widgets.lbl_lifeline_answer.get_visible(),
        "lifeline answer stayed visible"
    );
}

/// A wrong answer lands on the lost screen; Play Again starts a fresh
/// game with a restored board.
fn play_again_restores_the_board(app: &adw::Application) {
    let window = started_game(app);
    let widgets = window.widgets();

    // Advance to question 3 and use two lifelines so the restart has
    // something to restore.
    window.on_correct_answer();
    window.on_correct_answer();
    window.use_fifty_fifty_lifeline();
    window.use_call_lifeline();

    window.on_wrong_answer();
    assert_eq!(window.state().borrow().phase(), Phase::Lost);

    widgets.lost.play_again.emit_clicked();

    let state = window.state().borrow();
    assert_eq!(state.current_question(), 0);
    assert!(!state.is_locked());
    assert_eq!(state.phase(), Phase::Playing);
    drop(state);

    assert_eq!(widgets.lbl_money.text().as_str(), "£0");
    assert!(
        embedded_questions()
            .iter()
            .any(|question| question.question == widgets.lbl_question.text().as_str()),
        "the fresh game does not show a question from the bank"
    );

    for (index, button) in widgets.answer_buttons.iter().enumerate() {
        assert!(
            !button.has_css_class(CORRECT_CLASSES[index]),
            "highlight not cleared"
        );
        assert!(
            !button.has_css_class(INCORRECT_CLASSES[index]),
            "highlight not cleared"
        );
        assert!(button.get_visible(), "answer button not restored");
    }
    assert!(
        widgets.btn_fifty_fifty.get_visible(),
        "50/50 lifeline not restored"
    );
    assert!(widgets.btn_call.get_visible(), "call lifeline not restored");
    assert!(
        widgets.btn_audience.get_visible(),
        "audience lifeline not restored"
    );
    assert!(
        !widgets.lbl_lifeline_answer.get_visible(),
        "lifeline answer stayed visible"
    );
}

/// A wrong answer pays the highest cleared safe haven: £0 before
/// question 5 (the £1,000 haven), £1,000 up to question 10, £32,000
/// after (the £32,000 haven). The havens are the ladder's fixed
/// positions.
fn wrong_answer_pays_the_highest_cleared_haven(app: &adw::Application) {
    let cases = [
        (0, "£0"),       // lost question 1: no haven cleared
        (4, "£0"),       // lost the £1,000 question itself
        (5, "£1,000"),   // cleared the £1,000 haven
        (9, "£1,000"),   // lost the £32,000 question itself
        (10, "£32,000"), // cleared the £32,000 haven
        (14, "£32,000"), // lost the final £1,000,000 question
    ];
    for (index, prize) in cases {
        let window = started_game(app);
        window.state().borrow_mut().set_current_question(index);
        window.on_wrong_answer();
        assert_eq!(
            window.widgets().lost.message.text().as_str(),
            format!("Game over. You leave with {prize}."),
            "wrong answer at question index {index}"
        );
    }
}

fn last_correct_answer_wins(app: &adw::Application) {
    let window = started_game(app);
    let widgets = window.widgets();

    // A lifeline answer shown during the last question must not linger
    // under the win message.
    window.use_call_lifeline();
    assert!(widgets.lbl_lifeline_answer.get_visible());

    let mut state = window.state().borrow_mut();
    state.set_current_question(GAME_QUESTION_COUNT - 1);
    // In the real flow the answer click has already locked the game.
    state.lock();
    drop(state);

    window.on_correct_answer();

    // The win pays the ladder's top rung, whichever question the
    // shuffle put there.
    assert_eq!(widgets.lbl_money.text().as_str(), "£1,000,000");
    assert_eq!(window.state().borrow().phase(), Phase::Won);
    assert!(
        window.has_css_class("bg-sparks"),
        "sparkle background missing"
    );
    assert!(
        !widgets.lbl_lifeline_answer.get_visible(),
        "lifeline answer stayed visible under the win message"
    );
    assert!(
        widgets
            .won
            .message
            .text()
            .as_str()
            .contains("Congratulations"),
        "unexpected win message"
    );
    assert!(
        widgets.won.message.text().as_str().contains("£1,000,000"),
        "win message does not show the prize"
    );
    assert!(
        window.state().borrow().is_locked(),
        "game over should stay locked"
    );

    // Play Again starts a fresh game without the sparkle class.
    widgets.won.play_again.emit_clicked();
    let state = window.state().borrow();
    assert_eq!(state.phase(), Phase::Playing);
    assert_eq!(state.current_question(), 0);
    assert!(!state.is_locked());
    drop(state);
    assert!(
        !window.has_css_class("bg-sparks"),
        "sparkles stayed after the restart"
    );
    assert!(
        embedded_questions()
            .iter()
            .any(|question| question.question == widgets.lbl_question.text().as_str()),
        "the fresh game does not show a question from the bank"
    );
}

/// The game plays the full 15-rung show ladder, milestones included:
/// the ladder is the game's constant, so it reads the show's prizes
/// top to bottom whatever order the questions play in.
fn ladder_lists_the_fifteen_rungs_with_the_show_prizes(app: &adw::Application) {
    let window = started_game(app);
    let state = window.state().borrow();
    assert_eq!(state.game_questions().len(), 15);
    let milestones: Vec<usize> = state
        .game_questions()
        .iter()
        .enumerate()
        .filter_map(|(index, question)| question.milestone.then_some(index))
        .collect();
    assert_eq!(milestones, [4, 9, 14]);
    drop(state);

    let ladder = window.widgets().lbl_ladder.borrow();
    assert_eq!(ladder.len(), 15);
    let expected = [
        "£1,000,000",
        "£500,000",
        "£250,000",
        "£125,000",
        "£64,000",
        "£32,000",
        "£16,000",
        "£8,000",
        "£4,000",
        "£2,000",
        "£1,000",
        "£500",
        "£300",
        "£200",
        "£100",
    ];
    for (index, (label, prize)) in ladder.iter().zip(expected).enumerate() {
        assert_eq!(label.text().as_str(), prize, "wrong prize on rung {index}");
    }
}

/// Consecutive games (Play Again) never repeat a question: the game
/// plays the tiered no-repeat cycle, so six consecutive games stay
/// disjoint and every game climbs the 4/4/4/3 difficulty blocks. The
/// deck is reset first - the tests share one process, so earlier
/// games have already been drawn.
fn each_game_draws_a_fresh_question_order(app: &adw::Application) {
    millionaire_quiz::questions::reload_questions();

    let window = started_game(app);
    let mut orders = vec![window.state().borrow().game_questions().to_vec()];
    for _ in 0..5 {
        window.on_wrong_answer();
        window.widgets().lost.play_again.emit_clicked();
        orders.push(window.state().borrow().game_questions().to_vec());
    }

    let bank: std::collections::HashSet<&str> = embedded_questions()
        .iter()
        .map(|question| question.question.as_str())
        .collect();
    let block_levels = [
        "easy", "easy", "easy", "easy", "medium", "medium", "medium", "medium", "hard", "hard",
        "hard", "hard", "genius", "genius", "genius",
    ];
    for order in &orders {
        assert_eq!(
            order.len(),
            GAME_QUESTION_COUNT,
            "a game does not play a full fifteen"
        );
        let levels: Vec<&str> = order
            .iter()
            .map(|question| {
                question
                    .level
                    .as_deref()
                    .expect("the bundled bank is levelled")
            })
            .collect();
        assert_eq!(
            levels, block_levels,
            "a game does not climb the difficulty blocks"
        );
        for question in order {
            assert!(
                bank.contains(question.question.as_str()),
                "a game plays a question that is not in the bank"
            );
        }
    }

    // Six consecutive games from the fresh bank are pairwise
    // disjoint: the cycle guarantees no question plays twice before
    // the bank runs out.
    for pair in orders.windows(2) {
        let earlier: std::collections::HashSet<&str> = pair[0]
            .iter()
            .map(|question| question.question.as_str())
            .collect();
        assert!(
            pair[1]
                .iter()
                .all(|question| !earlier.contains(question.question.as_str())),
            "a Play Again game repeated a question"
        );
    }
}

/// Walking away keeps the prize of the last correct answer, not the
/// highest safe haven, and Play Again restores the board.
fn walking_away_keeps_the_last_correct_prize(app: &adw::Application) {
    let window = started_game(app);
    let widgets = window.widgets();

    window.on_correct_answer(); // £100, now on question 2
    window.on_correct_answer(); // £200, now on question 3
    window.use_fifty_fifty_lifeline();
    window.use_call_lifeline();

    // The walk-away button is an icon, so its meaning lives in the
    // tooltip. The icon lifelines are the same, and the tooltips
    // double as the screen reader's descriptions.
    assert_eq!(
        widgets.btn_walk_away.tooltip_text().as_deref(),
        Some("Walk Away"),
        "the walk-away tooltip is missing"
    );
    assert_eq!(
        widgets.btn_call.tooltip_text().as_deref(),
        Some("Phone a friend"),
        "the call lifeline tooltip is missing"
    );
    assert_eq!(
        widgets.btn_audience.tooltip_text().as_deref(),
        Some("Ask the audience"),
        "the audience lifeline tooltip is missing"
    );
    assert_eq!(
        widgets.btn_fifty_fifty.tooltip_text().as_deref(),
        Some("Remove two wrong answers"),
        "the 50:50 tooltip is missing"
    );

    // Walking away with winnings earns the full applause.
    let trumpet_before = widgets.wrong_answer_sound();
    let applause_before = widgets.well_done_full_sound();
    widgets.btn_walk_away.emit_clicked();

    assert_eq!(window.state().borrow().phase(), Phase::WalkedAway);
    assert_eq!(
        widgets
            .stack
            .visible_child_name()
            .expect("the stack has a visible child")
            .as_str(),
        "walked-away"
    );
    assert_eq!(
        widgets.walked_away.message.text().as_str(),
        "You walk away with £200."
    );
    assert_ne!(
        applause_before,
        widgets.well_done_full_sound(),
        "walking away with winnings must play the full applause"
    );
    assert_eq!(
        trumpet_before,
        widgets.wrong_answer_sound(),
        "walking away with winnings must skip the lose trumpet"
    );
    assert!(
        window.state().borrow().is_locked(),
        "game over should stay locked"
    );

    widgets.walked_away.play_again.emit_clicked();

    let state = window.state().borrow();
    assert_eq!(state.phase(), Phase::Playing);
    assert_eq!(state.current_question(), 0);
    assert!(!state.is_locked());
    drop(state);
    assert_eq!(widgets.lbl_money.text().as_str(), "£0");
    assert!(
        embedded_questions()
            .iter()
            .any(|question| question.question == widgets.lbl_question.text().as_str()),
        "the fresh game does not show a question from the bank"
    );
    for button in &widgets.answer_buttons {
        assert!(button.get_visible(), "answer button hidden after restart");
    }
    assert!(widgets.btn_fifty_fifty.get_visible());
    assert!(widgets.btn_call.get_visible());
    assert!(widgets.btn_audience.get_visible());
    assert!(!widgets.lbl_lifeline_answer.get_visible());
}

/// Walking away before answering anything pays nothing.
fn walking_away_on_the_first_question_pays_nothing(app: &adw::Application) {
    let window = started_game(app);
    let widgets = window.widgets();

    // Walking away empty-handed gets the lose trumpet, not the
    // applause.
    let trumpet_before = widgets.wrong_answer_sound();
    let applause_before = widgets.well_done_full_sound();
    widgets.btn_walk_away.emit_clicked();

    assert_eq!(window.state().borrow().phase(), Phase::WalkedAway);
    assert_eq!(
        widgets.walked_away.message.text().as_str(),
        "You walk away with £0."
    );
    assert_ne!(
        trumpet_before,
        widgets.wrong_answer_sound(),
        "walking away with nothing must play the lose trumpet"
    );
    assert_eq!(
        applause_before,
        widgets.well_done_full_sound(),
        "walking away with nothing must skip the applause"
    );
}

/// The walk-away click is ignored while an answer is pending, like the
/// lifelines.
fn walking_away_is_ignored_while_the_game_is_locked(app: &adw::Application) {
    let window = started_game(app);
    window.state().borrow_mut().lock();

    window.widgets().btn_walk_away.emit_clicked();

    assert_eq!(window.state().borrow().phase(), Phase::Playing);
    assert_eq!(
        window
            .widgets()
            .stack
            .visible_child_name()
            .unwrap()
            .as_str(),
        "game"
    );
    window.state().borrow_mut().unlock();
}

/// Walking away from the final question keeps the previous prize:
/// the ladder's second-to-top rung, whichever question the shuffle
/// put there.
fn walking_away_before_the_final_question_keeps_500_000(app: &adw::Application) {
    let window = started_game(app);
    window.state().borrow_mut().set_current_question(14);

    window.widgets().btn_walk_away.emit_clicked();

    assert_eq!(window.state().borrow().phase(), Phase::WalkedAway);
    assert_eq!(
        window.widgets().walked_away.message.text().as_str(),
        "You walk away with £500,000."
    );
}

/// Walking away after an answered question must not touch the
/// question's already-fired verdict timers: `SourceId::remove`
/// panics on a source that no longer exists (this crashed the game).
fn walking_away_after_an_answered_question_is_safe(app: &adw::Application) {
    let window = started_game(app);
    let widgets = window.widgets();

    // Play a full verdict chain on the real timers, so its sources
    // fire and destroy themselves.
    let correct = window.state().borrow().game_questions()[0].correct_index();
    widgets.answer_buttons[correct].emit_clicked();
    let advanced = || window.state().borrow().current_question() == 1;
    assert!(
        wait_until(Instant::now() + Duration::from_secs(10), advanced),
        "game did not advance within the timer delays"
    );

    widgets.btn_walk_away.emit_clicked();

    assert_eq!(window.state().borrow().phase(), Phase::WalkedAway);
    assert_eq!(
        widgets.walked_away.message.text().as_str(),
        "You walk away with £100."
    );
}

fn game_is_locked_until_verdict_is_revealed(app: &adw::Application) {
    let window = started_game(app);
    let widgets = window.widgets();

    let correct = window.state().borrow().game_questions()[0].correct_index();
    window.on_answer(correct);
    assert!(window.state().borrow().is_locked());
    assert!(widgets.answer_buttons[correct].has_css_class("btn-answer-pulse"));

    // Further input is ignored while the verdict is pending.
    let second = (correct + 1) % 4;
    window.on_answer(second);
    assert!(
        !widgets.answer_buttons[second].has_css_class("btn-answer-pulse"),
        "second click was not ignored"
    );
    window.use_fifty_fifty_lifeline();
    assert!(
        widgets
            .answer_buttons
            .iter()
            .all(|button| button.get_visible()),
        "lifeline used while the game was locked"
    );

    // The other lifelines are ignored while locked too.
    window.use_call_lifeline();
    window.use_audience_lifeline();
    assert!(
        !widgets.lbl_lifeline_answer.get_visible(),
        "lifeline answer shown while the game was locked"
    );

    // The verdict timer callback only invokes this handler.
    window.reveal_verdict(correct);
    assert!(widgets.answer_buttons[correct].has_css_class(CORRECT_CLASSES[correct]));
    assert!(
        !widgets.answer_buttons[correct].has_css_class("btn-answer-pulse"),
        "pulse not stopped at the verdict"
    );
}

fn call_and_audience_lifelines_show_their_text(app: &adw::Application) {
    let window = started_game(app);
    let widgets = window.widgets();
    let gq = window.state().borrow().game_questions().to_vec();

    // Click the real buttons, so the click wiring is exercised too.
    widgets.btn_call.emit_clicked();
    assert!(!widgets.btn_call.get_visible(), "call button not hidden");
    assert!(
        widgets.lbl_lifeline_answer.get_visible(),
        "lifeline answer not shown"
    );
    assert_eq!(
        widgets.lbl_lifeline_answer.text().as_str(),
        gq[0].lifeline_call_answer
    );

    widgets.btn_audience.emit_clicked();
    assert!(
        !widgets.btn_audience.get_visible(),
        "audience button not hidden"
    );
    assert_eq!(
        widgets.lbl_lifeline_answer.text().as_str(),
        format_audience_answer(&gq[0].lifeline_audience_answer)
    );
}

/// The welcome and end screen buttons play the UI click: a fresh
/// stream per click, and the Effects switch silences it like the
/// answer and lifeline sounds.
fn button_clicks_play_the_click_sound(app: &adw::Application) {
    let window = MillionaireQuizWindow::new(app);
    let widgets = window.widgets();

    let before = widgets.click_sound();
    widgets.currency_buttons[0].emit_clicked();
    let after = widgets.click_sound();
    assert_ne!(
        before, after,
        "a button click must build a fresh click stream"
    );
    if !silent_run() {
        expect_playing(&after, "the click did not play");
    }

    // The Effects switch silences the button clicks too.
    window.effects_toggle().change_state(&false.to_variant());
    assert!(
        widgets.effects_muted(),
        "the effects mute must cover the button clicks"
    );
    widgets.btn_start.emit_clicked();
    if !silent_run() {
        assert!(
            !widgets.click_sound().is_playing(),
            "a muted button click must stay silent"
        );
    }

    // Restore the shared settings file for the next scenarios.
    write_settings(GBP_SETTINGS);
}

/// The full answer flow with the real timers: click an answer, wait
/// through the 1500ms pulse and the 2200ms applause delays, and check
/// the game advanced on its own.
fn answer_flow_runs_with_real_timers(app: &adw::Application) {
    // This scenario pins the real durations: switch the fast delays
    // off for its run.
    millionaire_quiz::set_fast_test(false);
    let window = started_game(app);
    let widgets = window.widgets();
    let gq = window.state().borrow().game_questions().to_vec();

    // Wait the entrance out before clicking, like a real player: the
    // game refuses to lock an answer while the stagger runs.
    assert!(
        wait_until(Instant::now() + Duration::from_secs(2), || !window
            .entrance_open()),
        "the entrance did not finish"
    );
    // Click the correct answer for question 1.
    let correct = gq[0].correct_index();
    widgets.answer_buttons[correct].emit_clicked();
    assert!(window.state().borrow().is_locked());

    let advanced = || window.state().borrow().current_question() == 1;
    assert!(
        wait_until(Instant::now() + Duration::from_secs(10), advanced),
        "game did not advance to question 2 within the timer delays"
    );

    assert_eq!(
        widgets.lbl_money.text().as_str(),
        gq[0].money_earned_if_answered.as_str()
    );
    assert_eq!(
        widgets.lbl_question.text().as_str(),
        gq[1].question.as_str()
    );
    assert!(
        !widgets.answer_buttons[correct].has_css_class("btn-answer-pulse"),
        "pulse class left behind"
    );
    assert!(
        !widgets.answer_buttons[correct].has_css_class(CORRECT_CLASSES[correct]),
        "highlight not cleared after advancing"
    );

    millionaire_quiz::set_fast_test(true);
}

/// A wrong answer reaches the lost screen through the real timer chain
/// and Play Again starts a fresh game.
fn wrong_answer_flow_runs_with_real_timers(app: &adw::Application) {
    // This scenario pins the real durations: switch the fast delays
    // off for its run.
    millionaire_quiz::set_fast_test(false);
    let window = started_game(app);
    let widgets = window.widgets();

    // Wait the entrance out before clicking, like a real player: the
    // game refuses to lock an answer while the stagger runs.
    assert!(
        wait_until(Instant::now() + Duration::from_secs(2), || !window
            .entrance_open()),
        "the entrance did not finish"
    );
    // Click a wrong answer for question 1; the game must reach the lost
    // screen on its own (the verdict chain runs on real timers).
    let gq = window.state().borrow().game_questions().to_vec();
    let wrong = (gq[0].correct_index() + 1) % 4;
    widgets.answer_buttons[wrong].emit_clicked();
    assert!(window.state().borrow().is_locked());

    let lost = || window.state().borrow().phase() == Phase::Lost;
    assert!(
        wait_until(Instant::now() + Duration::from_secs(6), lost),
        "game did not reach the lost screen within the timer delays"
    );
    let message = widgets.lost.message.text();
    assert!(
        message.as_str().contains("£0"),
        "a question-1 loss should pay £0: {message}"
    );

    widgets.lost.play_again.emit_clicked();
    assert_eq!(window.state().borrow().phase(), Phase::Playing);
    assert!(
        embedded_questions()
            .iter()
            .any(|question| question.question == widgets.lbl_question.text().as_str()),
        "the fresh game does not show a question from the bank"
    );
    assert!(
        !widgets.answer_buttons[wrong].has_css_class(INCORRECT_CLASSES[wrong]),
        "highlight not cleared after restarting"
    );

    millionaire_quiz::set_fast_test(true);
}

/// The money ladder highlights the rung of the current question and
/// follows the game as it advances and restarts.
fn money_ladder_highlights_the_current_question(app: &adw::Application) {
    let window = started_game(app);
    let widgets = window.widgets();

    // The ladder lists the prizes highest first (the questions reversed).
    let is_highlighted = |question_index: usize| {
        widgets.lbl_ladder.borrow()[GAME_QUESTION_COUNT - 1 - question_index]
            .has_css_class("current")
    };
    assert!(is_highlighted(0), "first rung not highlighted at the start");
    assert!(!is_highlighted(1), "second rung highlighted at the start");

    window.on_correct_answer();
    assert!(
        is_highlighted(1),
        "highlight did not move after a correct answer"
    );
    assert!(!is_highlighted(0), "old rung stayed highlighted");

    // After two more correct answers and a wrong one, Play Again
    // restarts at the first rung.
    window.on_correct_answer();
    window.on_correct_answer();
    window.on_wrong_answer();
    widgets.lost.play_again.emit_clicked();
    assert!(
        is_highlighted(0),
        "first rung not highlighted after restart"
    );
}

/// The Help menu's "How to Play" entry mid-game shows the rules page
/// over the running game: the game is suspended, not abandoned, and
/// the welcome button offers Continue to return to it.
fn how_to_play_shows_the_rules_over_the_running_game(app: &adw::Application) {
    let window = started_game(app);
    let widgets = window.widgets();

    let _ = gtk::prelude::WidgetExt::activate_action(&window, "win.how-to-play", None);

    assert_eq!(
        widgets
            .stack
            .visible_child_name()
            .expect("the stack has a visible child")
            .as_str(),
        "welcome",
        "How to Play did not show the rules page"
    );
    assert_eq!(
        window.state().borrow().phase(),
        Phase::Playing,
        "mid-game How to Play must suspend, not end, the game"
    );
    assert_eq!(
        widgets
            .btn_start
            .label()
            .expect("the button has a label")
            .as_str(),
        "Continue",
        "the welcome button must offer Continue over a running game"
    );
}

/// Continue returns to the board exactly as it was left: the
/// 50/50-hidden answers stay hidden, the used lifelines stay gone
/// and the lifeline text stays visible.
fn continuing_after_how_to_play_keeps_the_board(app: &adw::Application) {
    let window = started_game(app);
    let widgets = window.widgets();

    widgets.btn_fifty_fifty.emit_clicked(); // hides B and C
    widgets.btn_call.emit_clicked(); // shows the call text
    let gq = window.state().borrow().game_questions().to_vec();
    let question = &gq[0];
    assert!(widgets.lbl_lifeline_answer.get_visible());

    let _ = gtk::prelude::WidgetExt::activate_action(&window, "win.how-to-play", None);
    widgets.btn_start.emit_clicked(); // Continue

    assert_eq!(
        widgets
            .stack
            .visible_child_name()
            .expect("the stack has a visible child")
            .as_str(),
        "game",
        "Continue did not return to the board"
    );
    assert_eq!(window.state().borrow().phase(), Phase::Playing);
    assert_eq!(widgets.lbl_question.text().as_str(), question.question);
    for (index, button) in widgets.answer_buttons.iter().enumerate() {
        let letter = answer_letter(index);
        let hidden = !button.get_visible();
        if question.lifeline_fifty_fifty_hide.contains(&letter) {
            assert!(hidden, "the 50/50-hidden answer {letter} reappeared");
        } else {
            assert!(!hidden, "answer {letter} visibility changed over the rules");
        }
    }
    assert!(
        !widgets.btn_fifty_fifty.get_visible(),
        "the used 50/50 lifeline came back after Continue"
    );
    assert!(
        !widgets.btn_call.get_visible(),
        "the used call lifeline came back after Continue"
    );
    assert!(
        widgets.lbl_lifeline_answer.get_visible(),
        "the call answer text was lost over the rules"
    );
}

/// Continue returns to the question in progress, prize included.
fn continuing_after_how_to_play_keeps_the_current_question(app: &adw::Application) {
    let window = started_game(app);
    let widgets = window.widgets();
    let gq = window.state().borrow().game_questions().to_vec();

    window.on_correct_answer(); // question 2

    let _ = gtk::prelude::WidgetExt::activate_action(&window, "win.how-to-play", None);
    widgets.btn_start.emit_clicked(); // Continue

    let state = window.state().borrow();
    assert_eq!(
        state.current_question(),
        1,
        "the question number did not survive"
    );
    drop(state);
    assert_eq!(
        widgets.lbl_question.text().as_str(),
        gq[1].question.as_str(),
        "Continue did not return to the question in progress"
    );
    assert_eq!(
        widgets.lbl_money.text().as_str(),
        gq[0].money_earned_if_answered.as_str()
    );
}

/// An answer clicked just before How to Play keeps its verdict: the
/// show does not pause, and the pending chain resolves after
/// Continue.
fn a_verdict_pending_during_how_to_play_resolves_after_continue(app: &adw::Application) {
    let window = started_game(app);
    let widgets = window.widgets();
    let gq = window.state().borrow().game_questions().to_vec();

    let correct = gq[0].correct_index();
    widgets.answer_buttons[correct].emit_clicked();
    assert!(window.state().borrow().is_locked());

    let _ = gtk::prelude::WidgetExt::activate_action(&window, "win.how-to-play", None);
    widgets.btn_start.emit_clicked(); // Continue

    let advanced = || window.state().borrow().current_question() == 1;
    assert!(
        wait_until(Instant::now() + Duration::from_secs(10), advanced),
        "the verdict did not resolve after Continue"
    );
    assert_eq!(
        widgets.lbl_money.text().as_str(),
        gq[0].money_earned_if_answered.as_str()
    );
    assert_eq!(
        widgets.lbl_question.text().as_str(),
        gq[1].question.as_str()
    );
}

/// From a finished game How to Play shows the welcome screen and the
/// button reads Start: it begins a fresh game, not a stale one.
fn how_to_play_after_the_game_ends_starts_a_new_game(app: &adw::Application) {
    let window = started_game(app);
    let widgets = window.widgets();

    window.on_wrong_answer();
    assert_eq!(window.state().borrow().phase(), Phase::Lost);

    let _ = gtk::prelude::WidgetExt::activate_action(&window, "win.how-to-play", None);

    assert_eq!(window.state().borrow().phase(), Phase::Welcome);
    assert_eq!(
        widgets
            .btn_start
            .label()
            .expect("the button has a label")
            .as_str(),
        "Start",
        "after a finished game the welcome button must offer Start"
    );

    widgets.btn_start.emit_clicked();

    assert_eq!(window.state().borrow().phase(), Phase::Playing);
    assert_eq!(window.state().borrow().current_question(), 0);
    assert_eq!(widgets.lbl_money.text().as_str(), "£0");
    assert!(
        embedded_questions()
            .iter()
            .any(|question| question.question == widgets.lbl_question.text().as_str()),
        "the fresh game does not show a question from the bank"
    );
    for button in &widgets.answer_buttons {
        assert!(button.get_visible(), "a fresh game must show all answers");
    }
}

/// The game controls stay keyboard reachable: the answers, the
/// lifelines and Walk Away are focusable, and each question lands the
/// focus on its first answer, so the whole game plays with the
/// keyboard alone. The focus assertions check the window's focus
/// widget: `has_focus` follows the window manager's activation state,
/// which the tests cannot control.
fn the_board_controls_are_keyboard_focusable(app: &adw::Application) {
    let window = started_game(app);
    let widgets = window.widgets();

    // Every board control must be reachable with Tab and activatable
    // with Space or Enter.
    for button in widgets.answer_buttons.iter() {
        assert!(button.is_focusable(), "an answer button is not focusable");
    }
    for button in [
        &widgets.btn_fifty_fifty,
        &widgets.btn_call,
        &widgets.btn_audience,
        &widgets.btn_walk_away,
    ] {
        assert!(button.is_focusable(), "a lifeline button is not focusable");
    }

    // The game lands the focus on the current question's first
    // answer, ready to answer with the keyboard.
    let first_answer_focused = || {
        window
            .root()
            .and_then(|root| root.focus())
            .is_some_and(|focused| {
                std::ptr::eq(
                    focused.as_ptr(),
                    widgets.answer_buttons[0]
                        .clone()
                        .upcast_ref::<gtk::Widget>()
                        .as_ptr(),
                )
            })
    };
    window.present();
    assert!(
        wait_until(Instant::now() + Duration::from_secs(5), || window.width()
            > 0),
        "window was not allocated"
    );
    if !wait_until(
        Instant::now() + Duration::from_millis(1500),
        first_answer_focused,
    ) {
        println!(
            "scenario note: the test window never took the focus (another window holds it), the focus-follow checks skipped"
        );
        window.close();
        return;
    }

    // Answering correctly advances the focus to the next question's
    // first answer, so the keyboard never loses its place.
    let correct = window.state().borrow().game_questions()[0].correct_index();
    window.on_answer(correct);
    assert!(
        wait_until(Instant::now() + Duration::from_secs(10), || {
            window.state().borrow().current_question() == 1 && first_answer_focused()
        }),
        "the next question did not focus its first answer"
    );

    window.close();
}

/// The library's setup entry point opens on the welcome screen; Start
/// begins the game with the full 15-question ladder.
fn activate_sets_up_the_game(app: &adw::Application) {
    let window = millionaire_quiz::activate(app);

    // A wrong resource prefix fails silently at runtime (GTK just warns),
    // so assert the stylesheet, sounds and questions made it into the
    // binary.
    for path in [
        "style.css",
        "sounds/click-a.ogg",
        "sounds/tap-b.ogg",
        "sounds/wellDone.ogg",
        "sounds/wellDone-full.ogg",
        "sounds/winCrowdCheering.ogg",
        "sounds/losetrumpet.ogg",
        "sounds/timeout.ogg",
        "questions.toml",
    ] {
        let data = gtk::gio::resources_lookup_data(
            &format!("{}/{}", millionaire_quiz::RESOURCE_BASE, path),
            gtk::gio::ResourceLookupFlags::NONE,
        )
        .unwrap_or_else(|_| panic!("GResource {path} not registered"));
        assert!(!data.is_empty(), "GResource {path} is empty");
    }

    let widgets = window.widgets();

    assert_eq!(
        adw::StyleManager::default().color_scheme(),
        adw::ColorScheme::ForceDark,
        "activate() did not force the dark color scheme"
    );
    assert_eq!(
        window.state().borrow().phase(),
        Phase::Welcome,
        "activate() should open the welcome screen"
    );

    widgets.btn_start.emit_clicked();

    assert_eq!(window.state().borrow().phase(), Phase::Playing);
    assert_eq!(widgets.lbl_money.text().as_str(), "£0");

    // A game plays the full 15-question ladder.
    assert_eq!(window.state().borrow().game_questions().len(), 15);
    assert_eq!(
        widgets.lbl_ladder.borrow().len(),
        15,
        "the ladder does not match the question set"
    );

    assert_eq!(
        widgets.lbl_question.text().as_str(),
        window.state().borrow().game_questions()[0]
            .question
            .as_str()
    );
}

/// The application built for `run()` has its quit and about actions and
/// the Ctrl+Q shortcut.
/// GApplication only answers action queries once registered, so this
/// registers under a test-only ID to avoid colliding with a running
/// instance of the game.
fn build_app_wires_the_actions() {
    let app = millionaire_quiz::build_app_with_id("io.github.angeloorru.millionaire-quiz.testapp");
    let _ = app.register(gtk::gio::Cancellable::NONE);

    assert!(app.has_action("quit"), "quit action missing");
    assert!(app.has_action("about"), "about action missing");
    // GTK resolves the portable "<primary>" to the platform modifier,
    // which is Control on Linux.
    assert_eq!(
        app.accels_for_action("app.quit"),
        ["<Control>q"],
        "Ctrl+Q shortcut missing"
    );
}
