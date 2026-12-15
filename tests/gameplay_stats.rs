//! The statistics recording and the stats page's tier rows.

mod common;
use gtk::prelude::*;

use common::{
    SCENARIO_FAILURES, init, open_statistics, run_scenario, started_game, stats_path, test_app,
};
use millionaire_quiz::questions::GAME_QUESTION_COUNT;
use millionaire_quiz::window::{MillionaireQuizWindow, Phase};
use std::time::Duration;

#[test]
fn gameplay_stats_scenarios() {
    // Held for the whole test: the guard removes the scratch dir on
    // drop, so a failing run leaves nothing behind.
    let _scratch = init("gameplay-stats");
    let app = test_app();

    run_scenario(
        &app,
        "statistics_record_a_finished_game",
        statistics_record_a_finished_game,
    );
    run_scenario(
        &app,
        "verdicts_record_the_questions_tier",
        verdicts_record_the_questions_tier,
    );
    run_scenario(
        &app,
        "statistics_suspend_a_running_game",
        statistics_suspend_a_running_game,
    );
    run_scenario(
        &app,
        "statistics_track_wins_and_streaks",
        statistics_track_wins_and_streaks,
    );
    run_scenario(
        &app,
        "statistics_count_timeouts_and_walk_aways_as_played",
        statistics_count_timeouts_and_walk_aways_as_played,
    );
    run_scenario(
        &app,
        "statistics_clear_removes_the_saved_file_and_resets_the_page",
        statistics_clear_removes_the_saved_file_and_resets_the_page,
    );
    run_scenario(
        &app,
        "the_tier_rows_show_recorded_tiers",
        the_tier_rows_show_recorded_tiers,
    );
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

/// A finished game writes the statistics: the games and streaks, the
/// answers and lifelines, and the answered question's tier in the
/// per-tier section.
fn statistics_record_a_finished_game(app: &adw::Application) {
    let window = started_game(app);
    let widgets = window.widgets();
    window.clear_statistics();
    assert!(
        !stats_path().exists(),
        "a clear removes the saved statistics"
    );
    assert!(
        window.has_action("statistics"),
        "the statistics action is missing"
    );

    window.use_fifty_fifty_lifeline();
    window.use_call_lifeline();
    let correct = window.state().borrow().game_questions()[0].correct_index();
    window.reveal_verdict(correct);
    window.on_correct_answer();
    window.on_wrong_answer();
    window.on_wrong_answer(); // the guard keeps this from double-counting

    let saved = std::fs::read_to_string(stats_path()).expect("the stats file exists");
    for expected in [
        "games_played = 1",
        "games_won = 0",
        "answers_total = 1",
        "answers_correct = 1",
        "lifeline_fifty_fifty = 1",
        "lifeline_call = 1",
    ] {
        assert!(saved.contains(expected), "missing {expected} in {saved}");
    }
    // The first question is easy, and a correct answer records the
    // tier in the saved statistics.
    assert!(
        saved.contains("[tier_correct]"),
        "the answered question's tier is missing: {saved}"
    );
    assert!(saved.contains("easy"), "the easy tier is missing: {saved}");

    open_statistics(&window);
    let stats_page = &widgets.stats;
    assert_eq!(
        widgets
            .stack
            .visible_child_name()
            .expect("the stack has a visible child")
            .as_str(),
        "stats"
    );
    assert_eq!(window.state().borrow().phase(), Phase::Lost);
    // The difficulty strip and the buttons sit directly on the panel,
    // outside the scrollable rows: a short window scrolls only the
    // rows, never the strip or the buttons away.
    let buttons_row = stats_page
        .btn_start
        .parent()
        .expect("Start lives in the button row");
    let panel = buttons_row
        .parent()
        .expect("the button row lives on the panel");
    assert!(
        panel.has_css_class("screen-panel"),
        "the buttons are not pinned to the panel"
    );
    let tier_parent = stats_page
        .tier_section
        .parent()
        .expect("the tier section lives on the panel");
    assert!(
        tier_parent.has_css_class("screen-panel"),
        "the difficulty strip is not pinned to the panel"
    );
    assert_eq!(stats_page.lbl_games_played.text().as_str(), "1");
    assert_eq!(stats_page.lbl_win_rate.text().as_str(), "0%");
    assert_eq!(stats_page.lbl_current_streak.text().as_str(), "0");
    assert_eq!(stats_page.lbl_best_streak.text().as_str(), "0");
    assert_eq!(stats_page.lbl_best_question.text().as_str(), "Question 2");
    assert_eq!(stats_page.lbl_correct.text().as_str(), "1 of 1, 100%");
    assert_eq!(stats_page.lbl_lifeline_fifty_fifty.text().as_str(), "1");
    assert_eq!(stats_page.lbl_lifeline_call.text().as_str(), "1");
    assert_eq!(stats_page.lbl_lifeline_audience.text().as_str(), "0");
    assert!(
        stats_page.tier_section.get_visible(),
        "the tier section stays hidden after a tiered answer"
    );
    assert_eq!(
        stats_page.tier_texts(),
        ["Easy", "1 of 1, 100%"],
        "the tier strip shows the answered question's tier"
    );
    assert_eq!(
        stats_page
            .btn_start
            .label()
            .expect("the Start button has a label")
            .as_str(),
        "Start"
    );
    assert_eq!(
        widgets
            .btn_start
            .label()
            .expect("the Start button has a label")
            .as_str(),
        "Start"
    );

    // The stats Start begins a fresh game.
    stats_page.btn_start.emit_clicked();
    assert_eq!(window.state().borrow().phase(), Phase::Playing);
    assert_eq!(
        widgets
            .stack
            .visible_child_name()
            .expect("the stack has a visible child")
            .as_str(),
        "game"
    );

    window.clear_statistics();
}

/// The verdict records the answered question's own tier, not the
/// rung: the easy first question and the medium fifth both land in
/// the stats page under their tiers.
fn verdicts_record_the_questions_tier(app: &adw::Application) {
    let window = started_game(app);
    let widgets = window.widgets();
    window.clear_statistics();

    // Rung 1 is easy: a correct answer records it.
    let correct = window.state().borrow().game_questions()[0].correct_index();
    window.reveal_verdict(correct);
    window.on_correct_answer();
    window.on_wrong_answer(); // ends the game, cancels the verdict timer

    // Rung 5 is medium: answer it from there.
    widgets.lost.play_again.emit_clicked();
    {
        let mut state = window.state().borrow_mut();
        state.set_current_question(4);
        state.lock();
    }
    let medium = {
        let state = window.state().borrow();
        state.game_questions()[4].clone()
    };
    assert_eq!(
        medium.level.as_deref(),
        Some("medium"),
        "rung 5 must carry a medium question"
    );
    let correct = medium.correct_index();
    window.reveal_verdict(correct);
    window.on_wrong_answer();

    open_statistics(&window);
    let stats_page = &widgets.stats;
    assert!(
        stats_page.tier_section.get_visible(),
        "the tier section stays hidden after two tiered answers"
    );
    assert_eq!(
        stats_page.tier_texts(),
        ["Easy", "1 of 1, 100%", "Medium", "1 of 1, 100%"],
        "the tiers come from the questions, not the rungs"
    );

    window.clear_statistics();
}

/// The statistics page suspends a running game like How to Play: the
/// phase stays Playing, the clock parks, and Continue returns to the
/// board.
fn statistics_suspend_a_running_game(app: &adw::Application) {
    let window = started_game(app);
    let widgets = window.widgets();
    window.clear_statistics();
    window.on_correct_answer(); // question 2, clock running

    open_statistics(&window);
    assert_eq!(window.state().borrow().phase(), Phase::Playing);
    assert_eq!(
        widgets
            .stack
            .visible_child_name()
            .expect("the stack has a visible child")
            .as_str(),
        "stats"
    );
    assert_eq!(
        widgets
            .btn_start
            .label()
            .expect("the Start button has a label")
            .as_str(),
        "Continue"
    );
    assert_eq!(
        widgets
            .stats
            .btn_start
            .label()
            .expect("the Start button has a label")
            .as_str(),
        "Continue"
    );

    let parked = widgets
        .timer
        .remaining()
        .expect("an open stats page parks the clock");
    std::thread::sleep(Duration::from_millis(200));
    let later = widgets.timer.remaining().expect("the clock stays parked");
    assert!(
        parked.saturating_sub(later) < Duration::from_millis(100),
        "the clock advanced while the stats page was open"
    );

    widgets.stats.btn_start.emit_clicked();
    assert_eq!(window.state().borrow().phase(), Phase::Playing);
    assert_eq!(
        widgets
            .stack
            .visible_child_name()
            .expect("the stack has a visible child")
            .as_str(),
        "game"
    );
    assert_eq!(window.state().borrow().current_question(), 1);
    std::thread::sleep(Duration::from_millis(200));
    assert!(
        widgets.timer.remaining().expect("the clock resumes") < later,
        "the clock did not resume after Continue"
    );

    window.on_wrong_answer();
    window.clear_statistics();
}

/// Wins feed the streaks and the win rate: fifteen correct answers
/// win the game, and a loss after two wins resets the current
/// streak while the best survives. The answers count only at the
/// verdict: direct `on_correct_answer` calls record none.
fn statistics_track_wins_and_streaks(app: &adw::Application) {
    let window = started_game(app);
    let widgets = window.widgets();
    window.clear_statistics();

    for _ in 0..GAME_QUESTION_COUNT {
        window.on_correct_answer();
    }
    assert_eq!(window.state().borrow().phase(), Phase::Won);
    open_statistics(&window);
    let stats_page = &widgets.stats;
    assert_eq!(stats_page.lbl_games_played.text().as_str(), "1");
    assert_eq!(stats_page.lbl_win_rate.text().as_str(), "100%");
    assert_eq!(stats_page.lbl_current_streak.text().as_str(), "1");
    assert_eq!(stats_page.lbl_best_streak.text().as_str(), "1");
    assert_eq!(stats_page.lbl_best_question.text().as_str(), "Question 15");
    assert_eq!(stats_page.lbl_correct.text().as_str(), "0 of 0, 0%");

    // A second win stretches the streaks.
    stats_page.btn_start.emit_clicked();
    for _ in 0..GAME_QUESTION_COUNT {
        window.on_correct_answer();
    }
    open_statistics(&window);
    assert_eq!(stats_page.lbl_games_played.text().as_str(), "2");
    assert_eq!(stats_page.lbl_current_streak.text().as_str(), "2");
    assert_eq!(stats_page.lbl_best_streak.text().as_str(), "2");

    // A loss resets the current streak; the best survives.
    stats_page.btn_start.emit_clicked();
    window.on_wrong_answer();
    open_statistics(&window);
    assert_eq!(stats_page.lbl_games_played.text().as_str(), "3");
    assert_eq!(stats_page.lbl_win_rate.text().as_str(), "67%");
    assert_eq!(stats_page.lbl_current_streak.text().as_str(), "0");
    assert_eq!(stats_page.lbl_best_streak.text().as_str(), "2");

    window.clear_statistics();
}

/// Timeouts and walk-aways count as played games, not wins.
fn statistics_count_timeouts_and_walk_aways_as_played(app: &adw::Application) {
    // A timeout, on a game started after the clear so question 1 is
    // recorded.
    let window = MillionaireQuizWindow::new(app);
    window.clear_statistics();
    window.widgets().btn_start.emit_clicked();
    window.on_timeout();
    open_statistics(&window);
    assert_eq!(window.widgets().stats.lbl_games_played.text().as_str(), "1");
    assert_eq!(window.widgets().stats.lbl_win_rate.text().as_str(), "0%");
    assert_eq!(
        window.widgets().stats.lbl_current_streak.text().as_str(),
        "0"
    );
    assert_eq!(window.widgets().stats.lbl_best_streak.text().as_str(), "0");
    assert_eq!(
        window.widgets().stats.lbl_best_question.text().as_str(),
        "Question 1"
    );
    window.clear_statistics();

    // A first-question walk-away.
    let walked = MillionaireQuizWindow::new(app);
    walked.clear_statistics();
    walked.widgets().btn_start.emit_clicked();
    walked.walk_away();
    open_statistics(&walked);
    assert_eq!(walked.widgets().stats.lbl_games_played.text().as_str(), "1");
    assert_eq!(walked.widgets().stats.lbl_win_rate.text().as_str(), "0%");
    assert_eq!(
        walked.widgets().stats.lbl_current_streak.text().as_str(),
        "0"
    );
    assert_eq!(
        walked.widgets().stats.lbl_best_question.text().as_str(),
        "Question 1"
    );
    walked.clear_statistics();
}

/// Clearing the statistics removes the saved file and zeroes the
/// page.
fn statistics_clear_removes_the_saved_file_and_resets_the_page(app: &adw::Application) {
    let window = started_game(app);
    let widgets = window.widgets();
    window.clear_statistics();
    window.on_wrong_answer();
    assert!(
        stats_path().exists(),
        "the finished game saved its statistics"
    );
    let saved = std::fs::read_to_string(stats_path()).expect("the stats file exists");
    assert!(
        saved.contains("games_played = 1"),
        "the game was not saved: {saved}"
    );

    open_statistics(&window);
    assert_eq!(widgets.stats.lbl_games_played.text().as_str(), "1");

    window.clear_statistics();
    assert!(
        !stats_path().exists(),
        "the clear removed the saved statistics"
    );
    let stats_page = &widgets.stats;
    assert_eq!(stats_page.lbl_games_played.text().as_str(), "0");
    assert_eq!(stats_page.lbl_win_rate.text().as_str(), "0%");
    assert_eq!(stats_page.lbl_current_streak.text().as_str(), "0");
    assert_eq!(stats_page.lbl_best_streak.text().as_str(), "0");
    assert_eq!(stats_page.lbl_best_question.text().as_str(), "-");
    assert_eq!(stats_page.lbl_correct.text().as_str(), "0 of 0, 0%");
    assert_eq!(stats_page.lbl_lifeline_fifty_fifty.text().as_str(), "0");
    assert!(!stats_page.tier_section.get_visible());

    // The confirm dialog's construction runs too (its response
    // cannot be driven headlessly).
    window.confirm_clear_statistics();
}

/// Recorded tier results appear in the stats page's per-tier strip,
/// in ladder order with a capital first letter, whatever the
/// recording order was.
fn the_tier_rows_show_recorded_tiers(app: &adw::Application) {
    let window = started_game(app);
    let widgets = window.widgets();
    window.clear_statistics();

    window.record_tier_result("genius", true);
    window.record_tier_result("medium", false);
    window.record_tier_result("hard", true);
    window.record_tier_result("easy", true);
    window.record_tier_result("easy", false);

    open_statistics(&window);
    let stats_page = &widgets.stats;
    assert!(
        stats_page.tier_section.get_visible(),
        "the tier strip stays hidden"
    );
    assert_eq!(
        stats_page.tier_texts(),
        [
            "Easy",
            "1 of 2, 50%",
            "Medium",
            "0 of 1, 0%",
            "Hard",
            "1 of 1, 100%",
            "Genius",
            "1 of 1, 100%"
        ],
        "the tier strip shows the recorded results in ladder order"
    );

    // A clear hides the tier section again.
    window.clear_statistics();
    assert!(
        !stats_page.tier_section.get_visible(),
        "the tier strip survived the clear"
    );
}
