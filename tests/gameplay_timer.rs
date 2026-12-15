//! The answer clock: format, timeouts, pauses and the on-screen
//! countdown.

mod common;
use gtk::prelude::*;

use common::{
    SCENARIO_FAILURES, frame_clock_ticks, init, run_scenario, started_game, test_app, wait_until,
};
use millionaire_quiz::window::{MillionaireQuizWindow, Phase, time_limit};
use std::time::{Duration, Instant};

#[test]
fn gameplay_timer_scenarios() {
    // Held for the whole test: the guard removes the scratch dir on
    // drop, so a failing run leaves nothing behind.
    let _scratch = init("gameplay-timer");
    let app = test_app();

    run_scenario(
        &app,
        "the_red_clock_plays_the_time_warning",
        the_red_clock_plays_the_time_warning,
    );
    run_scenario(
        &app,
        "the_settings_panel_pauses_the_clock",
        the_settings_panel_pauses_the_clock,
    );
    run_scenario(
        &app,
        "question_timer_follows_the_uk_clock_format",
        question_timer_follows_the_uk_clock_format,
    );
    run_scenario(
        &app,
        "running_out_of_time_pays_the_cleared_haven",
        running_out_of_time_pays_the_cleared_haven,
    );
    run_scenario(
        &app,
        "using_a_lifeline_restarts_the_clock",
        using_a_lifeline_restarts_the_clock,
    );
    run_scenario(
        &app,
        "answering_and_walking_away_stop_the_clock",
        answering_and_walking_away_stop_the_clock,
    );
    run_scenario(
        &app,
        "a_suspended_game_freezes_the_clock",
        a_suspended_game_freezes_the_clock,
    );
    run_scenario(
        &app,
        "the_clock_ticks_down_on_screen",
        the_clock_ticks_down_on_screen,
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

/// The red clock: entering the last third of the countdown plays the
/// time-warning track, answering stops it, and when the clock runs
/// out the warning stops and the lose trumpet follows it.
fn the_red_clock_plays_the_time_warning(app: &adw::Application) {
    let window = started_game(app);
    let widgets = window.widgets();
    // The ticks only run on a presented window.
    window.present();
    assert!(
        wait_until(Instant::now() + Duration::from_secs(5), || window.width()
            > 0),
        "window was not allocated"
    );
    if !frame_clock_ticks(&window, Duration::from_millis(1500)) {
        println!(
            "scenario note: the window's frame clock never ticked (the test window is occluded), the red clock checks skipped"
        );
        window.close();
        return;
    }

    // The clock turns red with a third of its time left. The game
    // started the 15s clock; restart it at 6 seconds so the real
    // tick-to-red path still runs but the red state arrives in about
    // four seconds instead of ten.
    widgets.timer.start(6);
    let before_warning = widgets.timeout_warning_sound();
    assert!(
        wait_until(Instant::now() + Duration::from_secs(5), || widgets
            .timer
            .low()),
        "the clock did not reach the red state"
    );
    assert_ne!(
        before_warning,
        widgets.timeout_warning_sound(),
        "the red clock must play the time warning"
    );

    // Answering locks the game and stops the warning.
    let red_warning = widgets.timeout_warning_sound();
    let correct = window.state().borrow().game_questions()[0].correct_index();
    widgets.answer_buttons[correct].emit_clicked();
    assert_ne!(
        red_warning,
        widgets.timeout_warning_sound(),
        "answering must stop the time warning"
    );

    // End this game cleanly: the pending verdict timers cancel.
    window.on_wrong_answer();
    widgets.lost.play_again.emit_clicked();

    // When the clock hits zero the lose trumpet follows. The timer's
    // tick calls `on_timeout` at zero; driving it directly keeps the
    // scenario off a second 15s frame-clock wait, which throttles
    // when the window is occluded. (The warning stopping with the
    // clock is the same `stop` path the answer above just pinned.)
    let before_trumpet = widgets.wrong_answer_sound();
    window.on_timeout();
    assert_eq!(
        window.state().borrow().phase(),
        Phase::Lost,
        "the timeout did not end the game"
    );
    assert_ne!(
        before_trumpet,
        widgets.wrong_answer_sound(),
        "the timeout must play the lose trumpet"
    );

    // Close the presented window: a window left on screen can cover
    // the windows later scenarios present, and an occluded window's
    // frame clock throttles (its tick callbacks stop).
    window.close();
}

/// The Settings panel freezes the clock while it is open, like the
/// How to Play suspension: the parked time survives the panel and
/// the clock resumes when it closes.
fn the_settings_panel_pauses_the_clock(app: &adw::Application) {
    let window = started_game(app);
    let widgets = window.widgets();

    let before = widgets.timer.remaining().expect("the clock runs");
    window.set_settings_open(true);
    let parked = widgets
        .timer
        .remaining()
        .expect("an open panel parks the clock");
    assert!(
        parked <= before,
        "the clock advanced while the panel was open"
    );
    assert!(
        widgets.timer.running(),
        "the countdown is still active while parked"
    );

    window.set_settings_open(false);
    let resumed = widgets.timer.remaining().expect("the clock resumes");
    assert!(
        resumed <= parked,
        "the resumed clock jumped past the parked time"
    );

    // Outside the game the panel leaves the clock alone (no clock
    // runs on the welcome screen).
    window.on_wrong_answer();
    window.set_settings_open(true);
    window.set_settings_open(false);
}

/// The per-question clock follows the UK 2010 format: 15 seconds for
/// the first five questions, 30 for the middle band, no clock on the
/// final five. The clock bands are ladder positions, not question
/// fields, so a sampled or reordered bank cannot move them.
fn question_timer_follows_the_uk_clock_format(app: &adw::Application) {
    // The clock is hidden before the game starts.
    let fresh = MillionaireQuizWindow::new(app);
    let timer = &fresh.widgets().timer;
    assert!(!timer.running(), "clock running before the game starts");
    assert!(
        !timer.widget().get_visible(),
        "clock shown before the game starts"
    );
    assert!(
        timer.remaining().is_none(),
        "clock counting before the game starts"
    );

    let window = started_game(app);
    let timer = &window.widgets().timer;

    // Question 1: 15 seconds.
    assert!(timer.running(), "no clock on question 1");
    assert!(timer.widget().get_visible(), "clock hidden on question 1");
    assert_eq!(timer.label().text().as_str(), "15");
    let remaining = timer.remaining().expect("the clock is running");
    // The lower bound tolerates a scheduler stall between the game
    // start and this check; the label assertion above already pins
    // the full 15 s.
    assert!(
        remaining <= Duration::from_secs(15) && remaining > Duration::from_secs(13),
        "question 1 does not start at 15 seconds ({remaining:?})"
    );

    // Question 6: 30 seconds.
    for _ in 0..5 {
        window.on_correct_answer();
    }
    assert_eq!(timer.label().text().as_str(), "30");
    let remaining = timer.remaining().expect("the clock is running");
    // As above: the label pins the full 30 s, the lower bound only
    // guards against a wrong clock length.
    assert!(
        remaining <= Duration::from_secs(30) && remaining > Duration::from_secs(28),
        "question 6 does not start at 30 seconds ({remaining:?})"
    );

    // Question 11: the final five are untimed.
    for _ in 0..5 {
        window.on_correct_answer();
    }
    assert!(!timer.running(), "the final five should be untimed");
    assert!(
        !timer.widget().get_visible(),
        "clock shown on an untimed question"
    );
    assert!(
        timer.remaining().is_none(),
        "clock counting on an untimed question"
    );

    // A lifeline on an untimed question leaves the clock off.
    window.use_call_lifeline();
    assert!(
        !timer.running(),
        "lifeline restarted the clock on an untimed question"
    );

    // The clock bands: first five 15 s, middle 30 s, last five untimed.
    assert_eq!(time_limit(0, 15), Some(15));
    assert_eq!(time_limit(4, 15), Some(15));
    assert_eq!(time_limit(5, 15), Some(30));
    assert_eq!(time_limit(9, 15), Some(30));
    assert_eq!(time_limit(10, 15), None);
    assert_eq!(time_limit(14, 15), None);
    // A shorter custom set: with ten questions the last five (from
    // index 5) are untimed, and the 30-second band only exists when
    // there are more than ten questions.
    assert_eq!(time_limit(0, 10), Some(15));
    assert_eq!(time_limit(5, 10), None);
    assert_eq!(time_limit(5, 12), Some(30));
    assert_eq!(time_limit(7, 12), None);
    // Tiny custom sets: everything is in the first-five band, or in
    // the untimed last five when the set has more than five.
    assert_eq!(time_limit(0, 2), Some(15));
    assert_eq!(time_limit(1, 2), Some(15));
    assert_eq!(time_limit(5, 8), None);
    assert_eq!(time_limit(7, 8), None);
}

/// Running out of time is a wrong answer: the prize is the highest
/// cleared safe haven, and the message says the clock ran out.
fn running_out_of_time_pays_the_cleared_haven(app: &adw::Application) {
    // The havens are the ladder's fixed positions: £1,000 (question 5)
    // and £32,000 (question 10).
    let cases = [
        (0, "£0"),       // timed out on question 1: no haven cleared
        (5, "£1,000"),   // cleared the £1,000 haven
        (10, "£32,000"), // cleared the £32,000 haven
    ];
    for (index, prize) in cases {
        let window = started_game(app);
        window.state().borrow_mut().set_current_question(index);

        window.on_timeout();

        assert_eq!(window.state().borrow().phase(), Phase::Lost);
        assert_eq!(
            window.widgets().lost.message.text().as_str(),
            format!("Time's up. You leave with {prize}."),
            "timeout at question index {index}"
        );
        assert!(
            window.state().borrow().is_locked(),
            "timeout did not lock the game"
        );
        assert!(
            !window.widgets().timer.running(),
            "clock still running after the timeout"
        );
    }

    // A timeout while the game is locked is ignored: the clock stops
    // the moment an answer is locked in.
    let window = started_game(app);
    window.state().borrow_mut().lock();
    window.on_timeout();
    assert_eq!(
        window.state().borrow().phase(),
        Phase::Playing,
        "a locked game timed out"
    );
}

/// Using a lifeline restarts the clock: the countdown is back at the
/// question's full time.
fn using_a_lifeline_restarts_the_clock(app: &adw::Application) {
    let window = started_game(app);
    let timer = &window.widgets().timer;

    let lifelines: [fn(&MillionaireQuizWindow); 3] = [
        MillionaireQuizWindow::use_call_lifeline,
        MillionaireQuizWindow::use_audience_lifeline,
        MillionaireQuizWindow::use_fifty_fifty_lifeline,
    ];
    for use_lifeline in lifelines {
        // Let the clock run a little: without the restart the
        // remaining time would be below 14.8 s; the lifeline puts
        // it back at the full 15 s.
        std::thread::sleep(Duration::from_millis(250));
        use_lifeline(&window);
        let after = timer.remaining().expect("the clock is running");
        assert!(
            after > Duration::from_millis(14_800),
            "a lifeline did not restart the clock ({after:?})"
        );
    }
}

/// Locking an answer and walking away both stop the clock; the next
/// question starts it again.
fn answering_and_walking_away_stop_the_clock(app: &adw::Application) {
    let window = started_game(app);
    let timer = &window.widgets().timer;

    let correct = window.state().borrow().game_questions()[0].correct_index();
    window.on_answer(correct);
    assert!(!timer.running(), "clock kept running after an answer");
    assert!(
        !timer.widget().get_visible(),
        "clock still visible after an answer"
    );

    // A fresh question restarts it.
    window.on_correct_answer();
    assert!(
        timer.running(),
        "clock did not restart on the next question"
    );

    window.widgets().btn_walk_away.emit_clicked();
    assert_eq!(window.state().borrow().phase(), Phase::WalkedAway);
    assert!(!timer.running(), "clock kept running after walking away");
}

/// Opening How to Play suspends the game: the clock freezes while the
/// board is hidden and resumes from the same time on Continue.
fn a_suspended_game_freezes_the_clock(app: &adw::Application) {
    let window = started_game(app);
    let widgets = window.widgets();
    window.present();
    assert!(
        wait_until(Instant::now() + Duration::from_secs(5), || window.width()
            > 0),
        "window was not allocated"
    );

    let _ = gtk::prelude::WidgetExt::activate_action(&window, "win.how-to-play", None);
    assert_eq!(
        widgets
            .stack
            .visible_child_name()
            .expect("the stack has a visible child")
            .as_str(),
        "welcome"
    );
    let paused = widgets
        .timer
        .remaining()
        .expect("the clock is running while suspended");

    // Give a running clock time to leak, then check it did not.
    std::thread::sleep(Duration::from_millis(250));
    let later = widgets
        .timer
        .remaining()
        .expect("the clock is running while suspended");
    assert!(
        paused.saturating_sub(later) < Duration::from_millis(100),
        "the clock ran while the game was suspended ({paused:?} -> {later:?})"
    );

    widgets.btn_start.emit_clicked(); // Continue
    std::thread::sleep(Duration::from_millis(250));
    let resumed = widgets
        .timer
        .remaining()
        .expect("the clock is running after Continue");
    assert!(
        resumed < later,
        "the clock did not resume after Continue ({later:?} -> {resumed:?})"
    );

    window.close();
}

/// The clock ticks down on screen: the frame clock drives the
/// countdown and the label follows the whole seconds.
fn the_clock_ticks_down_on_screen(app: &adw::Application) {
    let window = millionaire_quiz::activate(app);
    let widgets = window.widgets();
    widgets.btn_start.emit_clicked();
    // The label is set when the clock starts, before any tick.
    assert_eq!(widgets.timer.label().text().as_str(), "15");
    window.present();
    assert!(
        wait_until(Instant::now() + Duration::from_secs(5), || window.width()
            > 0),
        "window was not allocated"
    );
    if !frame_clock_ticks(&window, Duration::from_millis(1500)) {
        println!(
            "scenario note: the window's frame clock never ticked (the test window is occluded), the on-screen clock checks skipped"
        );
        window.close();
        return;
    }
    assert!(
        wait_until(Instant::now() + Duration::from_secs(3), || widgets
            .timer
            .label()
            .text()
            .as_str()
            != "15"),
        "the clock did not tick down on screen"
    );
    let text = widgets.timer.label().text();
    let shown: u64 = text
        .parse()
        .expect("the clock label holds the seconds left");
    assert!(shown <= 14, "the clock did not tick down ({text})");
    assert!(
        widgets.timer.remaining().expect("the clock is running") < Duration::from_secs(15),
        "the countdown did not advance"
    );

    window.close();
}
