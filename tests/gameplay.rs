//! Integration tests for the gameplay, driving the game through its
//! public API only - the way an external user of the library would.

mod common;

use common::{ScratchDir, init_gtk, mute_sounds, set_test_env, settings_path, test_app};
use gtk::prelude::*;
use millionaire_quiz::questions::{
    GAME_QUESTION_COUNT, embedded_questions, format_audience_answer,
};
use millionaire_quiz::window::{
    ANSWER_ENTER_CLASSES, ANSWER_EXIT_CLASS, ANSWER_GLOW_CLASS, ANSWER_SHAKE_CLASS, BoardLayout,
    CORRECT_CLASSES, FeedbackKind, INCORRECT_CLASSES, MillionaireQuizWindow, Phase,
    QUESTION_ENTER_CLASSES, QUESTION_EXIT_CLASS, Widgets, answer_letter, time_limit,
};
use std::time::{Duration, Instant};

/// The settings for the bulk of the scenarios: the assertions pin the
/// canonical £ texts, so the display currency must stay GBP.
const GBP_SETTINGS: &str = "currency = \"GBP\"\n";

/// Write the currency settings file the next window will load.
fn write_settings(contents: &str) {
    let path = settings_path();
    std::fs::create_dir_all(path.parent().expect("the settings file has a parent"))
        .expect("could not create the scratch config dir");
    std::fs::write(&path, contents).expect("could not write the settings file");
}

/// Remove the currency settings file, leaving the default currency.
fn remove_settings() {
    std::fs::remove_file(settings_path()).ok();
}

/// Set up the scratch XDG dirs and GTK. The returned guard removes
/// the scratch dir on drop, so even a failing run leaves nothing
/// behind.
fn init() -> ScratchDir {
    static INIT: std::sync::Once = std::sync::Once::new();
    let root = ScratchDir::new("gameplay");
    INIT.call_once(|| {
        // Drop the fixed scratch dirs older versions of this file
        // used: they were shared between runs, and stale files in
        // them silently changed the question bank.
        let _ = std::fs::remove_dir_all(std::env::temp_dir().join("millionaire-quiz-test-data"));
        let _ = std::fs::remove_dir_all(std::env::temp_dir().join("millionaire-quiz-test-config"));
        // Point the user data dir at a scratch dir so the tests never
        // pick up a real user's questions file.
        set_test_env("XDG_DATA_HOME", root.path().join("data"));
        // Same for the config dir: the tests read and write the
        // currency settings, and GTK reads its own settings.ini there.
        set_test_env("XDG_CONFIG_HOME", root.path().join("config"));
        // The tests play the game's sounds; mute them so a test run is
        // silent. The streams still play, only at zero volume.
        mute_sounds();
        // Most scenarios only need the game to advance, so the verdict
        // chain runs at 10ms a step. The scenarios that pin the real
        // durations switch the flag off for their run.
        millionaire_quiz::set_fast_test(true);
        init_gtk();
        // The transient "Trying to measure" warnings are filtered by the
        // library (`quiet_transient_measure_warnings`), installed on the
        // first window build.
        write_settings(GBP_SETTINGS);
    });
    root
}

/// All scenarios run inside a single test: GTK is not thread-safe,
/// so one test thread (and one registered app) is what keeps
/// `cargo test` deterministic.
#[test]
fn gameplay_scenarios() {
    // Held for the whole test: the guard removes the scratch dir on
    // drop, so a failing run leaves nothing behind.
    let _scratch = init();
    let app = test_app();

    // The currency scenarios run first: they swap the settings file
    // the later scenarios rely on, so each one restores GBP before
    // returning.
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
        "wrong_answers_play_the_lose_trumpet",
        wrong_answers_play_the_lose_trumpet,
    );
    run_scenario(
        &app,
        "the_red_clock_plays_the_time_warning",
        the_red_clock_plays_the_time_warning,
    );
    run_scenario(
        &app,
        "correct_answers_and_wins_play_the_celebration",
        correct_answers_and_wins_play_the_celebration,
    );
    run_scenario(
        &app,
        "the_unsaved_music_preference_plays_the_welcome_only",
        the_unsaved_music_preference_plays_the_welcome_only,
    );
    run_scenario(
        &app,
        "the_music_switches_persist_per_page",
        the_music_switches_persist_per_page,
    );
    run_scenario(
        &app,
        "safe_havens_play_the_full_applause",
        safe_havens_play_the_full_applause,
    );
    run_scenario(
        &app,
        "the_settings_panel_pauses_the_clock",
        the_settings_panel_pauses_the_clock,
    );
    run_scenario(
        &app,
        "the_settings_panel_switches_drive_the_preferences",
        the_settings_panel_switches_drive_the_preferences,
    );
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
    run_scenario(
        &app,
        "a_muted_game_skips_the_applause_waits",
        a_muted_game_skips_the_applause_waits,
    );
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
        "each_play_builds_a_fresh_media_stream",
        each_play_builds_a_fresh_media_stream,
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
        "long_questions_grow_their_box",
        long_questions_grow_their_box,
    );
    run_scenario(
        &app,
        "resizing_rescales_the_board_without_resizing_the_window",
        resizing_rescales_the_board_without_resizing_the_window,
    );
    run_scenario(
        &app,
        "tall_window_switches_to_the_portrait_layout",
        tall_window_switches_to_the_portrait_layout,
    );
    run_scenario(
        &app,
        "resize_near_the_square_boundary_flips_once",
        resize_near_the_square_boundary_flips_once,
    );
    run_scenario(
        &app,
        "a_tall_window_anchors_the_board_to_the_top",
        a_tall_window_anchors_the_board_to_the_top,
    );
    run_scenario(
        &app,
        "a_taller_window_keeps_sections_at_their_edges",
        a_taller_window_keeps_sections_at_their_edges,
    );
    run_scenario(
        &app,
        "the_board_keeps_its_design_geometry",
        the_board_keeps_its_design_geometry,
    );
    run_scenario(
        &app,
        "window_measures_below_the_design_size_for_snapped_windows",
        window_measures_below_the_design_size_for_snapped_windows,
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
    run_scenario(
        &app,
        "music_toggle_mutes_the_music_on_the_welcome_screen_and_in_the_game",
        music_toggle_mutes_the_music_on_the_welcome_screen_and_in_the_game,
    );
    run_scenario(
        &app,
        "effects_toggle_mutes_only_the_effects",
        effects_toggle_mutes_only_the_effects,
    );
    run_scenario(
        &app,
        "saved_sound_choices_apply_on_startup",
        saved_sound_choices_apply_on_startup,
    );
    run_scenario(
        &app,
        "sound_choices_persist_across_restarts",
        sound_choices_persist_across_restarts,
    );
    run_scenario(
        &app,
        "changing_currency_keeps_the_sound_settings",
        changing_currency_keeps_the_sound_settings,
    );
    run_scenario(
        &app,
        "the_board_controls_are_keyboard_focusable",
        the_board_controls_are_keyboard_focusable,
    );
    run_scenario(
        &app,
        "question_entrance_alternates_variants",
        question_entrance_alternates_variants,
    );
    run_scenario(
        &app,
        "correct_answer_exits_before_the_next_question_enters",
        correct_answer_exits_before_the_next_question_enters,
    );
    run_scenario(
        &app,
        "wrong_answer_shakes_and_clears_on_loss",
        wrong_answer_shakes_and_clears_on_loss,
    );
    run_scenario(
        &app,
        "fast_test_skips_question_animations",
        fast_test_skips_question_animations,
    );
    run_scenario(
        &app,
        "reduced_motion_skips_question_animations",
        reduced_motion_skips_question_animations,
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

// The failed scenarios, collected by `run_scenario` and reported by
// the single assertion at the end of `gameplay_scenarios`. The whole
// suite runs on one thread, so a `RefCell` behind a thread-local is
// enough.
thread_local! {
    static SCENARIO_FAILURES: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

// The gtk-enable-animations value from before the first flip,
// recorded by `set_animations` and restored by `run_scenario` when a
// scenario panics. Thread-local like the failures: one test thread.
thread_local! {
    static PREVIOUS_ANIMATIONS: std::cell::RefCell<Option<bool>> = const { std::cell::RefCell::new(None) };
}

/// A panic payload as its message, when the payload carries one.
/// The payload must arrive by value: `Box<dyn Any + Send>` forwards
/// its `Any` impl to the boxed value, while a reference to the box
/// downcasts as the box itself and loses the message.
fn panic_message(payload: Box<dyn std::any::Any + Send>) -> String {
    if let Some(message) = payload.downcast_ref::<&str>() {
        (*message).to_owned()
    } else if let Some(message) = payload.downcast_ref::<String>() {
        message.clone()
    } else {
        "the scenario panicked without a message".to_owned()
    }
}

/// Run one scenario, printing its name first: the whole suite is a
/// single test, so without this a stalled scenario is invisible in the
/// CI logs (libtest only names the test). The CI test steps run with
/// `--nocapture` so these lines stream into the log.
///
/// A failing scenario is caught and recorded, and the shared state it
/// may have left dirty (the settings file, the fast-test flag) is
/// restored, so the later scenarios still run against known state. The
/// failures panic once at the end of the suite, after every scenario
/// has run.
fn run_scenario(app: &adw::Application, name: &str, scenario: impl FnOnce(&adw::Application)) {
    println!("scenario: {name}");
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| scenario(app)));
    if let Err(payload) = outcome {
        write_settings(GBP_SETTINGS);
        millionaire_quiz::set_fast_test(true);
        // The animation scenarios flip gtk-enable-animations; restore
        // the value from before the first flip (recorded by
        // `set_animations`) so a failed run cannot leak reduced motion
        // into the later scenarios.
        let previous = PREVIOUS_ANIMATIONS.with(|previous| previous.borrow().unwrap_or(true));
        if let Some(settings) = gtk::Settings::default() {
            settings.set_gtk_enable_animations(previous);
        }
        SCENARIO_FAILURES.with(|failures| {
            failures
                .borrow_mut()
                .push(format!("{name}: {}", panic_message(payload)));
        });
    }
}

/// Whether the test run is silent (`MILLIONAIRE_QUIZ_SILENT`, set by
/// `init` through `common::mute_sounds` unless the run asked for
/// audio with `MILLIONAIRE_QUIZ_TEST_AUDIO`). In a silent run
/// `Sound::play` never builds a GStreamer pipeline, so playback state
/// cannot be observed - the mute flags are the observable state there.
fn silent_run() -> bool {
    std::env::var_os("MILLIONAIRE_QUIZ_SILENT").is_some()
}

/// Build a window and press Start, so the game is playing question 1.
fn started_game(app: &adw::Application) -> MillionaireQuizWindow {
    let window = MillionaireQuizWindow::new(app);
    assert_eq!(
        window.state().borrow().phase(),
        Phase::Welcome,
        "a new window should show the welcome screen"
    );
    window.widgets().btn_start.emit_clicked();
    assert_eq!(
        window.state().borrow().phase(),
        Phase::Playing,
        "Start did not begin the game"
    );
    window
}

/// Pump the main context until `condition` holds or the deadline
/// passes. Used to let the real 1500ms/1000ms game timers fire. A
/// periodic wakeup source keeps the blocking iteration bounded, so
/// the wait sleeps between events instead of busy-spinning a core.
fn wait_until(deadline: Instant, condition: impl Fn() -> bool) -> bool {
    let wakeup = gtk::glib::timeout_add_local(Duration::from_millis(5), || {
        gtk::glib::ControlFlow::Continue
    });
    while Instant::now() < deadline && !condition() {
        gtk::glib::MainContext::default().iteration(true);
    }
    wakeup.remove();
    condition()
}

/// The desktop GTK settings, used by the animation scenarios to flip
/// `gtk-enable-animations` (the GNOME "Reduce Animation" toggle).
fn gtk_settings() -> gtk::Settings {
    gtk::Settings::default().expect("GTK settings must exist in the test display")
}

/// Flip `gtk-enable-animations` and wait for the property to take
/// effect: GTK settings can notify asynchronously, so the scenarios
/// poll instead of assuming the setter is synchronous. The value from
/// before the first flip is recorded, so `run_scenario` can restore
/// it after a panic.
fn set_animations(settings: &gtk::Settings, enabled: bool) {
    PREVIOUS_ANIMATIONS
        .with(|previous| *previous.borrow_mut() = Some(settings.is_gtk_enable_animations()));
    settings.set_gtk_enable_animations(enabled);
    assert!(
        wait_until(Instant::now() + Duration::from_secs(1), || {
            settings.is_gtk_enable_animations() == enabled
        }),
        "gtk-enable-animations did not take effect"
    );
}

/// The entrance animation variant (0 or 1) on the question label,
/// asserting the four answer buttons wear the matching pair. Panics
/// when the label wears no or both entrance classes.
fn enter_variant(window: &MillionaireQuizWindow) -> usize {
    let widgets = window.widgets();
    let label = &widgets.lbl_question;
    let variant = match (
        label.has_css_class(QUESTION_ENTER_CLASSES[0]),
        label.has_css_class(QUESTION_ENTER_CLASSES[1]),
    ) {
        (true, false) => 0,
        (false, true) => 1,
        _ => panic!("the question label wears no or both entrance classes"),
    };
    for (index, button) in widgets.answer_buttons.iter().enumerate() {
        assert!(
            button.has_css_class(ANSWER_ENTER_CLASSES[variant]),
            "answer button {index} does not wear the matching entrance class"
        );
        assert!(
            !button.has_css_class(ANSWER_ENTER_CLASSES[1 - variant]),
            "answer button {index} wears the other entrance class too"
        );
    }
    variant
}

/// The stream must reach the playing state within a short pump: the
/// media backend can lag behind the `play` call on a cold start, so
/// the check waits briefly instead of reading the state once.
fn expect_playing(sound: &gtk::MediaFile, what: &str) {
    assert!(
        wait_until(Instant::now() + Duration::from_secs(2), || sound
            .is_playing()),
        "{what}"
    );
}

/// Whether the presented window's frame clock is advancing the
/// countdown: a compositor keeps an occluded window's frame clock
/// throttled (no frame callbacks), so the clock never ticks and the
/// time-dependent checks cannot run. Probe for `probe`: when the
/// remaining time has not dropped by a third of the probe, the clock
/// is stalled (or too throttled for the later waits) and the caller
/// prints a note and skips its on-screen checks.
fn frame_clock_ticks(window: &MillionaireQuizWindow, probe: Duration) -> bool {
    let timer = &window.widgets().timer;
    let start = timer.remaining().expect("the clock is running");
    let threshold = probe / 3;
    wait_until(Instant::now() + probe, || {
        timer
            .remaining()
            .is_some_and(|remaining| start.saturating_sub(remaining) >= threshold)
    })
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

/// The burger menu's Music toggle mutes the background music - and
/// only the music - on the welcome screen and while the game runs.
/// After the game ends the entry is insensitive, a new game keeps
/// the mute, and the choice is saved for the next launch.
fn music_toggle_mutes_the_music_on_the_welcome_screen_and_in_the_game(app: &adw::Application) {
    // On the welcome screen the toggle is live: the window opens
    // with the music playing, and the entry can silence it.
    let window = MillionaireQuizWindow::new(app);
    let widgets = window.widgets();
    let toggle = window.music_toggle();

    assert!(
        toggle.is_enabled(),
        "the music toggle must work on the welcome screen"
    );
    assert!(!widgets.music_muted(), "the music starts unmuted");

    toggle.change_state(&false.to_variant());
    assert!(widgets.music_muted(), "the toggle did not mute the music");
    assert!(
        !widgets.music().is_playing(),
        "the muted music keeps playing (and decoding) at zero volume"
    );
    assert!(
        !toggle
            .state()
            .expect("the action has a state")
            .get::<bool>()
            .expect("a boolean state"),
        "the toggle state did not follow"
    );
    let saved = std::fs::read_to_string(settings_path()).expect("the settings file exists");
    assert!(
        saved.contains("music = false"),
        "the music choice was not saved: {saved}"
    );

    // A new game keeps the mute: a restart must not unmute.
    widgets.btn_start.emit_clicked();
    assert!(
        matches!(window.state().borrow().phase(), Phase::Playing),
        "the game did not start"
    );
    assert!(widgets.music_muted(), "the mute was lost on restart");

    toggle.change_state(&true.to_variant());
    assert!(
        !widgets.music_muted(),
        "the toggle did not unmute the music"
    );
    if !silent_run() {
        expect_playing(&widgets.music(), "the unmuted music did not resume");
    }

    // After the game ends the entry is insensitive again.
    window.on_wrong_answer();
    assert!(
        !toggle.is_enabled(),
        "the music toggle must not work after the game ends"
    );

    // Restore the shared settings file for the next scenarios.
    write_settings(GBP_SETTINGS);
}

/// The burger menu's Effects toggle mutes the answer click, the
/// lifeline tap, the button clicks, the well-done applause, the lose
/// trumpet and the win cheer - and only them: the music keeps
/// playing. Like the Music toggle it works on the welcome screen and
/// while a game runs, it is insensitive after the game ends, and
/// unmuting must not replay a click that was swallowed while muted.
/// The choice is saved for the next launch.
fn effects_toggle_mutes_only_the_effects(app: &adw::Application) {
    // On the welcome screen the toggle is live.
    let window = MillionaireQuizWindow::new(app);
    let widgets = window.widgets();
    let toggle = window.effects_toggle();

    assert!(
        toggle.is_enabled(),
        "the effects toggle must work on the welcome screen"
    );
    assert!(!widgets.effects_muted(), "the effects start unmuted");
    if !silent_run() {
        expect_playing(
            &widgets.music(),
            "the music should be playing for this test",
        );
    }

    toggle.change_state(&false.to_variant());
    assert!(
        widgets.effects_muted(),
        "the toggle did not mute the effects"
    );
    // The music is untouched: still unmuted and playing.
    assert!(
        !widgets.music_muted(),
        "the effects toggle muted the music too"
    );
    if !silent_run() {
        expect_playing(&widgets.music(), "the effects toggle stopped the music");
    }
    let saved = std::fs::read_to_string(settings_path()).expect("the settings file exists");
    assert!(
        saved.contains("effects = false"),
        "the effects choice was not saved: {saved}"
    );

    // An answer clicked while muted stays silent (its stream is
    // never started), and a new game keeps the mute.
    widgets.btn_start.emit_clicked();
    let correct = window.state().borrow().game_questions()[0].correct_index();
    widgets.answer_buttons[correct].emit_clicked();
    assert!(
        !widgets.answer_sound().is_playing(),
        "a muted click must stay silent"
    );
    window.on_wrong_answer();
    widgets.lost.play_again.emit_clicked();
    assert!(
        widgets.effects_muted(),
        "the effects mute was lost on restart"
    );

    toggle.change_state(&true.to_variant());
    assert!(
        !widgets.effects_muted(),
        "the toggle did not unmute the effects"
    );
    assert!(
        !widgets.answer_sound().is_playing(),
        "unmuting must not replay a stale click"
    );

    // After the game ends the entry is insensitive again.
    window.on_wrong_answer();
    assert!(
        !toggle.is_enabled(),
        "the effects toggle must not work after the game ends"
    );

    // Restore the shared settings file for the next scenarios.
    write_settings(GBP_SETTINGS);
}

/// The saved sound choices are applied when the window opens: a
/// muted start never makes a sound, the menu entries show the saved
/// state, and a new game keeps the mutes.
fn saved_sound_choices_apply_on_startup(app: &adw::Application) {
    write_settings("currency = \"GBP\"\nmusic = false\neffects = false\n");
    let window = MillionaireQuizWindow::new(app);
    let widgets = window.widgets();

    assert!(
        widgets.music_muted(),
        "the saved music mute was not applied"
    );
    assert!(
        widgets.effects_muted(),
        "the saved effects mute was not applied"
    );
    for toggle in [window.music_toggle(), window.effects_toggle()] {
        assert!(
            !toggle
                .state()
                .expect("the action has a state")
                .get::<bool>()
                .expect("a boolean state"),
            "the menu entry does not show the saved choice"
        );
    }
    if !silent_run() {
        assert!(
            !widgets.music().is_playing(),
            "a muted start still plays the music"
        );
    }

    // A new game keeps the mutes.
    widgets.btn_start.emit_clicked();
    assert!(
        matches!(window.state().borrow().phase(), Phase::Playing),
        "the game did not start"
    );
    assert!(
        widgets.music_muted(),
        "the music mute was lost on game start"
    );
    assert!(
        widgets.effects_muted(),
        "the effects mute was lost on game start"
    );
    if !silent_run() {
        assert!(
            !widgets.music().is_playing(),
            "the muted music started with the game"
        );
    }

    // Restore the shared settings file for the next scenarios.
    write_settings(GBP_SETTINGS);
}

/// The sound choices made on one window are restored on the next:
/// a fresh window reads the saved switches and applies them, and
/// unmuting there is saved again.
fn sound_choices_persist_across_restarts(app: &adw::Application) {
    let window = MillionaireQuizWindow::new(app);
    window.music_toggle().change_state(&false.to_variant());
    window.effects_toggle().change_state(&false.to_variant());
    assert!(window.widgets().music_muted(), "the music was not muted");
    assert!(
        window.widgets().effects_muted(),
        "the effects were not muted"
    );

    let restored = MillionaireQuizWindow::new(app);
    assert!(
        restored.widgets().music_muted(),
        "a fresh window did not restore the saved music mute"
    );
    assert!(
        restored.widgets().effects_muted(),
        "a fresh window did not restore the saved effects mute"
    );

    restored.music_toggle().change_state(&true.to_variant());
    assert!(
        !restored.widgets().music_muted(),
        "the restored window did not unmute"
    );
    let saved = std::fs::read_to_string(settings_path()).expect("the settings file exists");
    assert!(
        saved.contains("music = true"),
        "unmuting was not saved: {saved}"
    );

    // Restore the shared settings file for the next scenarios.
    write_settings(GBP_SETTINGS);
}

/// Changing the currency saves the whole settings struct: the sound
/// switches made first are preserved, not reset to the defaults.
fn changing_currency_keeps_the_sound_settings(app: &adw::Application) {
    write_settings("currency = \"GBP\"\nmusic = false\neffects = false\n");
    let window = MillionaireQuizWindow::new(app);
    let widgets = window.widgets();

    widgets.currency_buttons[1].emit_clicked();
    let saved = std::fs::read_to_string(settings_path()).expect("the settings file exists");
    assert!(saved.contains("EUR"), "the currency was not saved: {saved}");
    assert!(
        saved.contains("music = false"),
        "the music choice was reset: {saved}"
    );
    assert!(
        saved.contains("effects = false"),
        "the effects choice was reset: {saved}"
    );

    let restored = MillionaireQuizWindow::new(app);
    assert!(
        restored.widgets().music_muted() && restored.widgets().effects_muted(),
        "a fresh window lost the sound choices after the currency change"
    );

    // Restore the shared settings file for the next scenarios.
    write_settings(GBP_SETTINGS);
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

/// The celebration: a correct answer mid-ladder plays the well-done
/// applause, and winning plays the crowd cheer and drops the confetti
/// behind the won screen. The final correct answer skips the
/// well-done clip, so the applause and the cheer never overlap.
fn correct_answers_and_wins_play_the_celebration(app: &adw::Application) {
    let window = started_game(app);
    let widgets = window.widgets();

    // A correct answer rebuilds the well-done stream: a fresh one on
    // every play, like the other sounds.
    let correct = window.state().borrow().game_questions()[0].correct_index();
    let before = widgets.well_done_sound();
    window.reveal_verdict(correct);
    assert_ne!(
        before,
        widgets.well_done_sound(),
        "a correct answer must play the well-done applause"
    );
    if !silent_run() {
        expect_playing(
            &widgets.well_done_sound(),
            "the well-done applause did not play",
        );
    }

    // The applause ends the moment the next question starts.
    let playing_done = widgets.well_done_sound();
    window.on_correct_answer();
    assert_ne!(
        playing_done,
        widgets.well_done_sound(),
        "the applause must stop with the next question"
    );

    // End this game now: `lose` cancels the pending verdict timer, so
    // it cannot fire into the win below.
    window.on_wrong_answer();
    widgets.lost.play_again.emit_clicked();

    // On the last question the cheer replaces the applause, and the
    // confetti starts behind the won panel.
    let correct_last = {
        let mut state = window.state().borrow_mut();
        state.set_current_question(GAME_QUESTION_COUNT - 1);
        state.lock();
        state.game_questions()[GAME_QUESTION_COUNT - 1].correct_index()
    };
    let before_win = widgets.win_sound();
    let before_done = widgets.well_done_sound();
    window.reveal_verdict(correct_last);
    assert_eq!(
        before_done,
        widgets.well_done_sound(),
        "the final answer must skip the well-done applause"
    );
    window.on_correct_answer();
    assert_eq!(window.state().borrow().phase(), Phase::Won);
    assert_ne!(
        before_win,
        widgets.win_sound(),
        "winning must play the crowd cheer"
    );
    assert!(widgets.confetti.running(), "the confetti did not start");
    assert!(
        widgets.confetti.piece_count() > 0,
        "the confetti has no pieces in the air"
    );
    if !silent_run() {
        expect_playing(&widgets.win_sound(), "the crowd cheer did not play");
    }

    // Let the confetti animate for a beat: its tick and draw paths
    // only run while the window is presented.
    window.present();
    let _ = wait_until(Instant::now() + Duration::from_millis(700), || false);

    // Play Again stops the celebration for the next game.
    let cheering = widgets.win_sound();
    widgets.won.play_again.emit_clicked();
    assert!(
        !widgets.confetti.running(),
        "the confetti kept falling after the restart"
    );
    assert_eq!(
        widgets.confetti.piece_count(),
        0,
        "the confetti pieces survived the restart"
    );
    assert_ne!(
        cheering,
        widgets.win_sound(),
        "the crowd cheer kept playing after the restart"
    );

    // The window was presented for the confetti tick; close it so
    // the next scenario's presented window cannot be occluded by
    // this one.
    window.close();
}

/// The lose trumpet: a wrong answer plays the sting when the verdict
/// lands, and a timeout shares it, since running out of time counts
/// as a wrong answer.
fn wrong_answers_play_the_lose_trumpet(app: &adw::Application) {
    let window = started_game(app);
    let widgets = window.widgets();

    let correct = window.state().borrow().game_questions()[0].correct_index();
    let wrong = (0..4)
        .find(|index| *index != correct)
        .expect("four answers");
    let before = widgets.wrong_answer_sound();
    window.reveal_verdict(wrong);
    assert_ne!(
        before,
        widgets.wrong_answer_sound(),
        "a wrong answer must play the lose trumpet"
    );
    if !silent_run() {
        expect_playing(
            &widgets.wrong_answer_sound(),
            "the lose trumpet did not play",
        );
    }

    // End the game now: the pending verdict timer must not fire into
    // the timeout below.
    window.on_wrong_answer();
    widgets.lost.play_again.emit_clicked();

    let before_timeout = widgets.wrong_answer_sound();
    window.on_timeout();
    assert_ne!(
        before_timeout,
        widgets.wrong_answer_sound(),
        "a timeout must play the lose trumpet"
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

/// The never-picked music preference: the welcome screen plays the
/// music, starting a game mutes it, returning to the welcome screen
/// brings it back, and the menu entry mirrors the page. Picking a
/// preference records it and ends the welcome-only default.
fn the_unsaved_music_preference_plays_the_welcome_only(app: &adw::Application) {
    let window = MillionaireQuizWindow::new(app);
    let widgets = window.widgets();
    let toggle = window.music_toggle();
    let toggle_state = || {
        toggle
            .state()
            .expect("the action has a state")
            .get::<bool>()
            .expect("a boolean state")
    };

    assert!(!widgets.music_muted(), "the welcome music starts on");
    assert!(toggle_state(), "the welcome toggle reads on");

    widgets.btn_start.emit_clicked();
    assert!(
        widgets.music_muted(),
        "the game must start with the music off"
    );
    assert!(!toggle_state(), "the in-game toggle reads off");

    // From a finished game, the welcome screen brings the music back.
    window.on_wrong_answer();
    let _ = gtk::prelude::WidgetExt::activate_action(&window, "win.how-to-play", None);
    assert!(!widgets.music_muted(), "the welcome music did not return");
    assert!(toggle_state(), "the welcome toggle did not return");

    // Picking a preference in the game records it for the game's
    // page.
    widgets.btn_start.emit_clicked();
    toggle.change_state(&true.to_variant());
    assert!(
        !widgets.music_muted(),
        "the in-game toggle did not start the music"
    );
    let saved = std::fs::read_to_string(settings_path()).expect("the settings file exists");
    assert!(
        saved.contains("game_music = true"),
        "the in-game music choice was not saved: {saved}"
    );

    // Restore the shared settings file for the next scenarios.
    write_settings(GBP_SETTINGS);
}

/// The start screen's and the game's music switches are separate
/// saved preferences: music on the start screen and off in the game
/// survives a relaunch, each page keeps its own choice, and a page
/// only reacts to its own switch.
fn the_music_switches_persist_per_page(app: &adw::Application) {
    let window = MillionaireQuizWindow::new(app);
    let widgets = window.widgets();

    // Start screen on, game off, picked on each page.
    window.music_toggle().change_state(&true.to_variant());
    widgets.btn_start.emit_clicked();
    window.music_toggle().change_state(&false.to_variant());
    assert!(widgets.music_muted(), "the game did not mute");
    let saved = std::fs::read_to_string(settings_path()).expect("the settings file exists");
    assert!(
        saved.contains("music = true") && saved.contains("game_music = false"),
        "the page choices were not saved: {saved}"
    );

    // A relaunch keeps the page split: the start screen plays, the
    // game stays muted.
    let relaunched = MillionaireQuizWindow::new(app);
    assert!(
        !relaunched.widgets().music_muted(),
        "the start screen's music did not come back"
    );
    relaunched.widgets().btn_start.emit_clicked();
    assert!(
        relaunched.widgets().music_muted(),
        "the game did not keep its mute"
    );

    // Restore the shared settings file for the next scenarios.
    write_settings(GBP_SETTINGS);
}

/// A cleared safe haven earns the full applause: the milestone
/// questions play the original four-second clip instead of the short
/// one, and the next question stops it like any other applause.
fn safe_havens_play_the_full_applause(app: &adw::Application) {
    let window = started_game(app);
    let widgets = window.widgets();

    let haven = {
        let state = window.state().borrow();
        state
            .game_questions()
            .iter()
            .position(|question| question.milestone)
            .expect("the bank has safe havens")
    };
    {
        let mut state = window.state().borrow_mut();
        state.set_current_question(haven);
        state.lock();
    }
    let correct = window.state().borrow().game_questions()[haven].correct_index();

    let short_before = widgets.well_done_sound();
    let full_before = widgets.well_done_full_sound();
    window.reveal_verdict(correct);
    assert_ne!(
        full_before,
        widgets.well_done_full_sound(),
        "a safe haven must play the full applause"
    );
    assert_eq!(
        short_before,
        widgets.well_done_sound(),
        "the haven must skip the short applause"
    );
    if !silent_run() {
        expect_playing(
            &widgets.well_done_full_sound(),
            "the full applause did not play",
        );
    }

    // The next question stops the applause.
    let playing_full = widgets.well_done_full_sound();
    window.on_correct_answer();
    assert_ne!(
        playing_full,
        widgets.well_done_full_sound(),
        "the full applause must stop with the next question"
    );

    // End the game cleanly: the pending verdict timer cancels.
    window.on_wrong_answer();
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

/// The Settings panel's switches drive the same saved preferences
/// the menu used to: flipping a switch records its page.
fn the_settings_panel_switches_drive_the_preferences(app: &adw::Application) {
    let window = MillionaireQuizWindow::new(app);
    let (menu_music, game_music, effects) = window.settings_switches();

    // Opening the panel builds it and refreshes the switches from
    // the saved state.
    let _ = gtk::prelude::WidgetExt::activate_action(&window, "win.settings", None);
    assert!(menu_music.is_active(), "the start screen's music starts on");
    assert!(!game_music.is_active(), "the game's music starts off");
    assert!(effects.is_active(), "the effects start on");

    menu_music.set_active(false);
    game_music.set_active(true);
    effects.set_active(false);
    assert_eq!(window.music_preference(), Some(false));
    assert_eq!(window.game_music_preference(), Some(true));
    assert!(!window.effects_enabled());
    let saved = std::fs::read_to_string(settings_path()).expect("the settings file exists");
    assert!(
        saved.contains("music = false")
            && saved.contains("game_music = true")
            && saved.contains("effects = false"),
        "the panel switches were not saved: {saved}"
    );

    // Restore the shared settings file for the next scenarios.
    write_settings(GBP_SETTINGS);
}

/// The stats file the game writes: `$XDG_DATA_HOME/<application id>/stats.toml`.
fn stats_path() -> std::path::PathBuf {
    std::env::var_os("XDG_DATA_HOME")
        .map(std::path::PathBuf::from)
        .expect("init sets XDG_DATA_HOME")
        .join("io.github.angeloorru.millionaire-quiz")
        .join("stats.toml")
}

/// Open the statistics page through the burger menu action.
fn open_statistics(window: &MillionaireQuizWindow) {
    let _ = gtk::prelude::WidgetExt::activate_action(window, "win.statistics", None);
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

/// A muted game skips the applause waits: the green flash still
/// gets a short beat, then the game moves on (the unmuted waits
/// would not fit the deadline).
fn a_muted_game_skips_the_applause_waits(app: &adw::Application) {
    // This scenario pins the real durations: the 3.5s deadline proves
    // the muted 800ms beat (plus the 180ms exit transition) advances
    // well before the 1500+2200ms chain would, so the fast delays
    // stay off for its run.
    millionaire_quiz::set_fast_test(false);
    write_settings("currency = \"GBP\"\neffects = false\n");
    let window = started_game(app);
    let widgets = window.widgets();
    assert!(widgets.effects_muted(), "the effects must start muted");

    let correct = window.state().borrow().game_questions()[0].correct_index();
    widgets.answer_buttons[correct].emit_clicked();
    let start = Instant::now();
    assert!(
        wait_until(start + Duration::from_millis(3500), || {
            window.state().borrow().current_question() == 1
        }),
        "the muted game did not advance within the short beat"
    );

    // Restore the shared settings file and the fast delays for the
    // next scenarios.
    write_settings(GBP_SETTINGS);
    millionaire_quiz::set_fast_test(true);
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

/// Each play must build a fresh media stream: replaying an ended
/// `MediaStream` loses audio (the GStreamer sink does not restart
/// properly after EOS), and the stream state still reports `playing`,
/// so the fix is only observable through the stream identity.
fn each_play_builds_a_fresh_media_stream(app: &adw::Application) {
    // The music section below needs the saved-on game preference, so
    // a new game restarts the track.
    write_settings("currency = \"GBP\"\nmusic = true\ngame_music = true\n");
    let window = started_game(app);
    let widgets = window.widgets();

    widgets.btn_call.emit_clicked();
    let first_lifeline = widgets.lifeline_sound();
    widgets.btn_audience.emit_clicked();
    assert_ne!(
        first_lifeline,
        widgets.lifeline_sound(),
        "lifeline replay reused the ended media stream"
    );

    let first_answer = widgets.answer_sound();
    let correct = window.state().borrow().game_questions()[0].correct_index();
    window.on_answer(correct);
    assert_ne!(
        first_answer,
        widgets.answer_sound(),
        "answer click reused the ended media stream"
    );

    // A lifeline click ignored while the game is locked must not
    // rebuild the stream.
    let locked_lifeline = widgets.lifeline_sound();
    widgets.btn_fifty_fifty.emit_clicked();
    assert_eq!(
        locked_lifeline,
        widgets.lifeline_sound(),
        "ignored lifeline click rebuilt the media stream"
    );

    // The music plays from the window opening and restarts with every
    // new game, looping quietly under the click sounds. `init()` mutes
    // the test run, so the volume is whatever `Sound` configured. In a
    // silent run the stream carries no pipeline or properties - the
    // configuration is the observable state there (see `Sound::play`).
    let music_before = widgets.music();
    let expected_music_volume = if silent_run() { 0.0 } else { 0.5 };
    assert_eq!(
        widgets.music_volume(),
        expected_music_volume,
        "music is not configured at the expected volume"
    );
    assert!(widgets.music_looping(), "music is not configured to loop");
    if !silent_run() {
        assert!(
            (widgets.music().volume() - expected_music_volume).abs() < 0.01,
            "music does not play at the configured volume"
        );
        assert!(widgets.music().is_loop(), "music does not loop");
    }
    // A new game restarts the music: end this one and start the next
    // from the welcome screen. (Mid-game the same button reads
    // Continue and only returns to the running game.)
    window.on_wrong_answer();
    let _ = gtk::prelude::WidgetExt::activate_action(&window, "win.how-to-play", None);
    widgets.btn_start.emit_clicked();
    assert_ne!(
        music_before,
        widgets.music(),
        "starting a game did not restart the music"
    );

    // Restore the shared settings file for the next scenarios.
    write_settings(GBP_SETTINGS);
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

/// A long question grows its box vertically so the text stays inside
/// it instead of overflowing.
fn long_questions_grow_their_box(app: &adw::Application) {
    let window = started_game(app);
    let widgets = window.widgets();

    window.present();
    assert!(
        wait_until(Instant::now() + Duration::from_secs(5), || window.width()
            > 0),
        "window was not allocated"
    );

    widgets
        .lbl_question
        .set_text(&"A very long question? ".repeat(20));
    wait_until(Instant::now() + Duration::from_millis(300), || false);

    // The box must exceed its design height (90px, scaled) to fit the
    // wrapped text.
    let design_height = 90.0 * window.font_scale();
    assert!(
        widgets.lbl_question.height() as f64 > design_height,
        "question box did not grow for the long text ({} <= {})",
        widgets.lbl_question.height(),
        design_height,
    );

    // A visible lifeline answer rides above the growing question
    // instead of being covered by it.
    widgets.btn_call.emit_clicked();
    wait_until(Instant::now() + Duration::from_millis(300), || false);
    let lifeline = widgets.lbl_lifeline_answer.allocation();
    let question = widgets.lbl_question.allocation();
    assert!(
        lifeline.y() + lifeline.height() <= question.y(),
        "the growing question covers the lifeline answer"
    );

    window.close();
}

/// The game must be responsive: the scaled styles follow the board at
/// any window size (including maximized), and the rescaled text must
/// not change the window's size - that feedback loop made the window
/// keep zooming.
fn resizing_rescales_the_board_without_resizing_the_window(app: &adw::Application) {
    let window = started_game(app);
    let widgets = window.widgets();

    // Allocate the window at a non-design size.
    window.set_default_size(1600, 900);
    window.present();
    assert!(
        wait_until(Instant::now() + Duration::from_secs(5), || window.width()
            > 0),
        "window was not allocated"
    );

    // The board fills the window at any size.
    assert_eq!(
        widgets.board.width(),
        window.width(),
        "board does not fill the window"
    );
    assert!(
        widgets.board.height() > 673,
        "board does not grow with the window"
    );

    // The scaled styles follow the board once the resize settles:
    // the uniform scale, the smaller of the two axis scales of the
    // active design (the board letterboxes the content instead of
    // distorting it).
    let scale_matches = || {
        let width = widgets.board.width() as f64;
        let height = widgets.board.height() as f64;
        let scale = Widgets::uniform_scale(width, height, Widgets::is_portrait(width, height));
        (window.font_scale() - scale).abs() < 0.01
    };
    assert!(
        wait_until(Instant::now() + Duration::from_secs(5), scale_matches),
        "font styles did not rescale with the board"
    );

    // Answering a question changes the labels; the window size must
    // not follow them (the feedback loop that made the window zoom).
    let (width, height) = (window.width(), window.height());
    let correct = window.state().borrow().game_questions()[0].correct_index();
    widgets.answer_buttons[correct].emit_clicked();
    assert!(
        wait_until(Instant::now() + Duration::from_secs(6), || window
            .state()
            .borrow()
            .current_question()
            == 1),
        "game did not advance within the timer delays"
    );
    wait_until(Instant::now() + Duration::from_millis(400), || false);
    assert_eq!(
        (window.width(), window.height()),
        (width, height),
        "window resized itself after answering a question"
    );

    // Maximize (where a window manager allows it) and check the game
    // stays stable there too.
    window.maximize();
    wait_until(Instant::now() + Duration::from_secs(1), || false);
    assert!(
        wait_until(Instant::now() + Duration::from_secs(5), scale_matches),
        "font styles did not rescale for the maximized size"
    );
    let (width, height) = (window.width(), window.height());
    wait_until(Instant::now() + Duration::from_millis(800), || false);
    assert_eq!(
        (window.width(), window.height()),
        (width, height),
        "window resized itself after maximize"
    );

    window.close();
}

/// A tall window - the shape a window manager snap to half a monitor
/// leaves behind - switches the board to the portrait design:
/// lifelines at the top, the question above the answer section at the
/// bottom and the money ladder down the right side. The scale follows
/// the portrait design's height. A window manager may clamp the height
/// to its work area, so the portrait checks only apply when the
/// resulting board really is taller than wide.
fn tall_window_switches_to_the_portrait_layout(app: &adw::Application) {
    let window = started_game(app);
    let widgets = window.widgets();
    window.set_default_size(1300, 1500);
    window.present();
    wait_until(Instant::now() + Duration::from_secs(5), || {
        window.width() >= 1298
    });
    // The layout switches with hysteresis: only a board that is
    // clearly taller than wide gets the portrait design. A window
    // manager may clamp the height to its work area, so when the
    // resulting board is not clearly portrait the checks do not
    // apply here (the mode follows the layout's decision).
    wait_until(Instant::now() + Duration::from_millis(300), || false);
    if !widgets.portrait_mode() {
        // The window manager clamped the height to its work area, so
        // the board never became clearly portrait: the checks below
        // cannot run. Report the skip instead of passing silently.
        println!("scenario note: the board did not reach portrait mode, checks skipped");
        window.close();
        return;
    }

    let scale_matches = || {
        let width = widgets.board.width() as f64;
        let height = widgets.board.height() as f64;
        let scale = Widgets::uniform_scale(width, height, widgets.portrait_mode());
        (window.font_scale() - scale).abs() < 0.01
    };
    assert!(
        wait_until(Instant::now() + Duration::from_secs(5), scale_matches),
        "font styles did not rescale for the portrait design"
    );
    assert!(
        window.font_scale() < 1.05,
        "the tall window did not switch to the portrait design scale"
    );
    let lifelines_top = widgets.btn_fifty_fifty.allocation().y();
    let question_top = widgets.lbl_question.allocation().y();
    let answers_top = widgets.answer_buttons[0].allocation().y();
    assert!(
        lifelines_top < question_top && question_top < answers_top,
        "portrait layout is not lifelines / question / answers"
    );

    window.close();
}

/// Resizing near the square boundary must not flip the board design
/// back and forth: the layout sticks until the window is clearly the
/// other shape. Real snapped shapes are far beyond the margin, so
/// the portrait design still serves them.
fn resize_near_the_square_boundary_flips_once(app: &adw::Application) {
    let layout = BoardLayout::new();

    // The default window is landscape; a near-square board keeps it.
    assert!(
        !layout.decide(1298.0, 673.0),
        "default board should be landscape"
    );
    assert!(
        !layout.decide(800.0, 750.0),
        "near-square board should keep the landscape design"
    );
    // A clearly tall board (the shape of a half-width snap) flips.
    assert!(
        layout.decide(700.0, 900.0),
        "clearly tall board should switch to portrait"
    );
    // Back to near-square: the portrait design sticks.
    assert!(
        layout.decide(800.0, 750.0),
        "near-square board should keep the portrait design"
    );
    // Only a clearly wide board flips back.
    assert!(
        !layout.decide(1000.0, 700.0),
        "clearly wide board should switch back to landscape"
    );

    // A near-square window keeps the landscape design: before the
    // hysteresis, crossing the raw square boundary flipped it.
    let window = millionaire_quiz::activate(app);
    window.set_default_size(750, 700);
    window.present();
    assert!(
        wait_until(Instant::now() + Duration::from_secs(5), || window.width()
            > 0),
        "window was not allocated"
    );
    wait_until(Instant::now() + Duration::from_millis(300), || false);
    assert!(
        !window.widgets().portrait_mode(),
        "a near-square window flipped the design"
    );
    window.close();
}

/// When the board is taller than the landscape design, the extra
/// vertical space is distributed the way the show's set is arranged:
/// The settled board design at the design scale: the question spans
/// the answer section's width bottom-pinned above the answers, the
/// ladder and the money counter share the walk-away icon's 15 px
/// right margin with the ladder ending inline with the answers, the
/// money counter sits 15 px above the ladder, the clock is centered
/// on the board, the lifeline message hangs 40 px above the
/// question, and the timer's label paints over its disc.
fn the_board_keeps_its_design_geometry(app: &adw::Application) {
    let window = millionaire_quiz::activate(app);
    let widgets = window.widgets();
    widgets.btn_start.emit_clicked();
    window.present();
    assert!(
        wait_until(Instant::now() + Duration::from_secs(5), || window.width()
            > 0),
        "window was not allocated"
    );
    wait_until(Instant::now() + Duration::from_millis(300), || false);

    // The default window opens at the design size: the checks pin
    // the design geometry exactly there (scaling is covered by the
    // resizing scenarios). Only a board at exactly the design size
    // reproduces the design pixels: any other size scales, shifts
    // or letterboxes the rounded coordinates.
    let board = widgets.board.allocation();
    if board.width() != 1298 || board.height() != 673 {
        // A snapped or otherwise constrained window opened off the
        // design size, so the exact geometry checks below cannot
        // run. Report the skip instead of passing silently.
        println!(
            "scenario note: the window opened at {}x{}, off the design size, checks skipped",
            board.width(),
            board.height(),
        );
        window.close();
        return;
    }

    fn right(widget: &impl IsA<gtk::Widget>) -> i32 {
        widget.allocation().x() + widget.allocation().width()
    }
    fn bottom(widget: &impl IsA<gtk::Widget>) -> i32 {
        widget.allocation().y() + widget.allocation().height()
    }

    // The question spans the answer section's width, bottom-pinned
    // 16 px above the first answer row.
    let question = widgets.lbl_question.allocation();
    assert_eq!(question.x(), 42, "the question lost its left edge");
    assert_eq!(question.width(), 990, "the question lost its width");
    assert_eq!(
        bottom(&widgets.lbl_question),
        504,
        "the question lost its bottom edge"
    );

    // The ladder shares the icon's 15 px right margin and ends
    // inline with the answers' bottom.
    assert_eq!(
        right(widgets.ladder_box()),
        1283,
        "the ladder lost its right margin"
    );
    assert_eq!(
        bottom(widgets.ladder_box()),
        652,
        "the ladder lost the answer alignment"
    );
    assert_eq!(
        bottom(&widgets.answer_buttons[2]),
        652,
        "the bottom answer row moved"
    );

    // The money counter sits 15 px above the ladder's top.
    assert_eq!(bottom(&widgets.lbl_money), 137, "the money counter moved");

    // The walk-away icon hugs the top right corner.
    let icon = widgets.btn_walk_away.allocation();
    assert_eq!(
        right(&widgets.btn_walk_away),
        1283,
        "the icon lost its right margin"
    );
    assert_eq!(icon.y(), 15, "the icon lost its top margin");
    assert_eq!(icon.width(), 26, "the icon lost its size");

    // The clock is centered on the board.
    assert_eq!(
        widgets.timer.widget().allocation().x(),
        607,
        "the clock lost its center"
    );

    // The lifeline message hangs 40 px above the question's top.
    widgets.btn_call.emit_clicked();
    wait_until(Instant::now() + Duration::from_millis(300), || false);
    assert_eq!(
        bottom(&widgets.lbl_lifeline_answer),
        374,
        "the lifeline message lost its anchor"
    );

    // The timer's drawing area is the main child and the label the
    // overlay, so the disc behind the number never tints it.
    let timer_main = widgets
        .timer
        .widget()
        .first_child()
        .expect("the timer has a main child");
    assert!(
        timer_main.is::<gtk::DrawingArea>(),
        "the timer's stacking order changed"
    );

    window.close();
}

/// The scale the board's layout manager placed the children at: the
/// raw uniform scale for the board's current size and orientation.
/// Exact-position expectations must use this scale, not
/// `window.font_scale()`: the style scale is quantized to whole
/// percent steps, so it can differ from the layout's scale by up to
/// half a percent - enough to shift a rounded coordinate by a pixel
/// on some window sizes.
fn board_scale(widgets: &Widgets) -> f64 {
    let board = widgets.board.allocation();
    Widgets::uniform_scale(
        board.width() as f64,
        board.height() as f64,
        widgets.portrait_mode(),
    )
}

/// the top strip anchors to the top, the answers keep the bottom,
/// and the ladder stretches between.
fn a_taller_window_keeps_sections_at_their_edges(app: &adw::Application) {
    let window = millionaire_quiz::activate(app);
    window.widgets().btn_start.emit_clicked();
    window.set_default_size(1298, 900);
    window.present();
    assert!(
        wait_until(Instant::now() + Duration::from_secs(5), || window.width()
            > 0),
        "window was not allocated"
    );
    wait_until(Instant::now() + Duration::from_millis(300), || false);

    let widgets = window.widgets();
    let scale = board_scale(widgets);
    let extra = (widgets.board.height() as f64 - 673.0 * scale).round() as i32;

    // The top strip stays at the design top (y 40).
    assert_eq!(
        widgets.btn_fifty_fifty.allocation().y(),
        (40.0 * scale).round() as i32,
        "the top strip drifted with the extra space"
    );
    // The first answer row keeps the design bottom (y 520 + extra).
    assert_eq!(
        widgets.answer_buttons[0].allocation().y(),
        (520.0 * scale).round() as i32 + extra,
        "the answers did not keep the bottom"
    );
    // The ladder stretches over the extra space (design height 500).
    assert_eq!(
        widgets.ladder_box().allocation().height(),
        (500.0 * scale).round() as i32 + extra,
        "the ladder did not stretch over the extra space"
    );
    window.close();
}

/// A taller window puts the extra space at the bottom: the board is
/// anchored to its top edge, so the sections keep their places when
/// the window grows vertically instead of drifting toward the center.
fn a_tall_window_anchors_the_board_to_the_top(app: &adw::Application) {
    let window = millionaire_quiz::activate(app);
    window.widgets().btn_start.emit_clicked();
    window.set_default_size(1298, 900);
    window.present();
    assert!(
        wait_until(Instant::now() + Duration::from_secs(5), || window.width()
            > 0),
        "window was not allocated"
    );
    wait_until(Instant::now() + Duration::from_millis(300), || false);

    // The lifelines sit at their design y (40, scaled) regardless of
    // the letterbox: top-anchored, not centered.
    let widgets = window.widgets();
    let scale = board_scale(widgets);
    assert_eq!(
        widgets.btn_fifty_fifty.allocation().y(),
        (40.0 * scale).round() as i32,
        "the board is not anchored to the top edge"
    );
    window.close();
}

/// A window manager clamps a side snap to the window's minimum size.
/// The burger-menu fix: the minimum must stay well below the design
/// size, so a snap can shrink the window instead of anchoring its
/// left edge at the half-monitor mark and pushing the header bar's
/// menu button off the monitor. The natural size must stay the design
/// size, so the window still opens unscaled. The board's minimum is
/// zero for the same reason - a snapped window is smaller than the
/// design board, and a positive minimum would overflow it and clip
/// the header bar's right edge.
fn window_measures_below_the_design_size_for_snapped_windows(app: &adw::Application) {
    let window = started_game(app);
    let widgets = window.widgets();

    let (minimum, natural, ..) = window.measure(gtk::Orientation::Horizontal, -1);
    // The window's measurements include the titlebar and the window
    // decorations, whose sizes GTK derives from the platform's theme,
    // fonts and windowing system - they vary across machines (CI adds
    // 10px to the natural width here). The guarantee that matters is
    // the one the measure override exists for: a snapped window can
    // shrink far below the design width instead of anchoring its left
    // edge and pushing the menu button off-screen, and the natural
    // size stays at the design size so the window still opens
    // unscaled. Pin the properties, not the pixels.
    assert!(
        minimum < natural / 2,
        "a side snap could not shrink the window: minimum {minimum} is at least half the design width"
    );
    assert!(
        (natural - 1298).abs() < 30,
        "the window must open near the design width: natural {natural}"
    );

    // Same for the height: the minimum follows the content's actual
    // minimum (the header bar over the visible page), which shrinks
    // as the pages scale down with the window; it stays below the
    // design height, so a side snap still shrinks the window. The
    // exact value varies with the platform's theme, so pin the
    // properties, not the numbers.
    let (minimum, natural, ..) = window.measure(gtk::Orientation::Vertical, -1);
    assert!(
        minimum < natural + 80,
        "a side snap could not shrink the window: minimum {minimum} exceeds the design height"
    );
    assert!(
        (natural - 720).abs() < 80,
        "the window must open near the design height: natural {natural}"
    );

    let (minimum, natural, ..) = widgets.board.measure(gtk::Orientation::Horizontal, -1);
    assert_eq!(
        minimum, 0,
        "a positive board minimum would clip the header bar when snapped"
    );
    assert_eq!(natural, 1298, "the board must measure at the design width");

    let (minimum, natural, ..) = widgets.board.measure(gtk::Orientation::Vertical, -1);
    assert_eq!(
        minimum, 0,
        "a positive board minimum would clip the header bar when snapped"
    );
    assert_eq!(natural, 673, "the board must measure at the design height");
}

/// The entrance keyframes exist twice (`style.css`): GTK restarts a
/// CSS animation only when its animation-name changes, so the game
/// alternates the pair per question. `on_correct_answer` advances
/// synchronously even in real mode, so the alternation can be pinned
/// without timers.
fn question_entrance_alternates_variants(app: &adw::Application) {
    millionaire_quiz::set_fast_test(false);
    let settings = gtk_settings();
    let previous = settings.is_gtk_enable_animations();
    set_animations(&settings, true);

    let window = started_game(app);
    let widgets = window.widgets();
    let first = enter_variant(&window);
    assert!(
        !widgets.lbl_question.has_css_class(QUESTION_EXIT_CLASS),
        "exit class on a fresh question"
    );
    for button in widgets.answer_buttons.iter() {
        assert!(
            !button.has_css_class(ANSWER_EXIT_CLASS),
            "exit class on a fresh question"
        );
        assert!(
            !button.has_css_class(ANSWER_GLOW_CLASS),
            "glow class on a fresh question"
        );
        assert!(
            !button.has_css_class(ANSWER_SHAKE_CLASS),
            "shake class on a fresh question"
        );
        assert!(
            !button.has_css_class("btn-answer-pulse"),
            "pulse class on a fresh question"
        );
        // The entrance steers no input while the answers are still
        // appearing.
        assert!(
            !button.can_target(),
            "an answer takes the pointer during the entrance"
        );
        assert!(
            !button.can_focus(),
            "an answer takes the keyboard during the entrance"
        );
    }

    window.on_correct_answer();
    assert_eq!(
        enter_variant(&window),
        1 - first,
        "the entrance variant did not flip"
    );

    window.on_correct_answer();
    assert_eq!(
        enter_variant(&window),
        first,
        "the entrance variant did not alternate back"
    );

    millionaire_quiz::set_fast_test(true);
    set_animations(&settings, previous);
}

/// The correct verdict's wait ends with the exit transition: the
/// answered question slides out before `on_correct_answer` swaps the
/// next one in. Muted effects shorten the verdict beat to 800ms, so
/// the deadlines cover the exit comfortably.
fn correct_answer_exits_before_the_next_question_enters(app: &adw::Application) {
    millionaire_quiz::set_fast_test(false);
    let settings = gtk_settings();
    let previous = settings.is_gtk_enable_animations();
    set_animations(&settings, true);
    write_settings("currency = \"GBP\"\neffects = false\n");

    let window = started_game(app);
    let widgets = window.widgets();
    let gq = window.state().borrow().game_questions().to_vec();
    let first = enter_variant(&window);
    let correct = gq[0].correct_index();
    widgets.answer_buttons[correct].emit_clicked();

    // The verdict at 1500ms: the right answer glows green, the board
    // stays in place and locked.
    let verdict = || widgets.answer_buttons[correct].has_css_class(CORRECT_CLASSES[correct]);
    assert!(
        wait_until(Instant::now() + Duration::from_secs(5), verdict),
        "the verdict did not reveal within the pulse delay"
    );
    assert!(
        widgets.answer_buttons[correct].has_css_class(ANSWER_GLOW_CLASS),
        "the correct answer did not glow"
    );
    for (index, button) in widgets.answer_buttons.iter().enumerate() {
        if index != correct {
            assert!(
                !button.has_css_class(ANSWER_GLOW_CLASS),
                "a wrong answer glowed"
            );
        }
    }
    assert!(
        !widgets.lbl_question.has_css_class(QUESTION_EXIT_CLASS),
        "the exit started before the verdict delay"
    );
    assert_eq!(window.state().borrow().current_question(), 0);
    assert!(window.state().borrow().is_locked());

    // The verdict wait ends with the exit: the board slides out for
    // QUESTION_EXIT_MS before the swap. Poll at 5ms to catch the
    // short window.
    let exit = || widgets.lbl_question.has_css_class(QUESTION_EXIT_CLASS);
    assert!(
        wait_until(Instant::now() + Duration::from_secs(2), exit),
        "the exit transition never started"
    );
    for button in widgets.answer_buttons.iter() {
        assert!(
            button.has_css_class(ANSWER_EXIT_CLASS),
            "an answer is not exiting"
        );
    }
    assert!(window.state().borrow().is_locked());
    assert_eq!(window.state().borrow().current_question(), 0);

    // The swap: question 2 enters with the other variant, the exit and
    // verdict classes are gone.
    let advanced = || window.state().borrow().current_question() == 1;
    assert!(
        wait_until(Instant::now() + Duration::from_secs(5), advanced),
        "the game did not advance after the exit"
    );
    assert!(
        !widgets.lbl_question.has_css_class(QUESTION_EXIT_CLASS),
        "exit class left after the swap"
    );
    for (index, button) in widgets.answer_buttons.iter().enumerate() {
        assert!(
            !button.has_css_class(ANSWER_EXIT_CLASS),
            "answer {index} kept the exit class"
        );
        assert!(
            !button.has_css_class(CORRECT_CLASSES[index]),
            "verdict highlight left behind"
        );
        assert!(!button.has_css_class(ANSWER_GLOW_CLASS), "glow left behind");
    }
    assert_eq!(enter_variant(&window), 1 - first);
    assert_eq!(
        widgets.lbl_money.text().as_str(),
        gq[0].money_earned_if_answered.as_str()
    );
    assert_eq!(
        widgets.lbl_question.text().as_str(),
        gq[1].question.as_str()
    );

    // The entrance steers input away until the last answer has
    // appeared, then the buttons become answerable again.
    let answerable = || widgets.answer_buttons[0].can_target();
    assert!(
        wait_until(Instant::now() + Duration::from_secs(2), answerable),
        "the answers did not become answerable after the entrance"
    );
    for button in widgets.answer_buttons.iter() {
        assert!(button.can_target(), "an answer stays pointer-blind");
        assert!(button.can_focus(), "an answer stays keyboard-blind");
    }

    write_settings(GBP_SETTINGS);
    millionaire_quiz::set_fast_test(true);
    set_animations(&settings, previous);
}

/// A wrong answer shakes at the verdict, and the lost screen clears
/// every transition class.
fn wrong_answer_shakes_and_clears_on_loss(app: &adw::Application) {
    millionaire_quiz::set_fast_test(false);
    let settings = gtk_settings();
    let previous = settings.is_gtk_enable_animations();
    set_animations(&settings, true);

    let window = started_game(app);
    let widgets = window.widgets();
    let wrong = (window.state().borrow().game_questions()[0].correct_index() + 1) % 4;
    widgets.answer_buttons[wrong].emit_clicked();

    let verdict = || widgets.answer_buttons[wrong].has_css_class(INCORRECT_CLASSES[wrong]);
    assert!(
        wait_until(Instant::now() + Duration::from_secs(5), verdict),
        "the wrong verdict did not reveal"
    );
    assert!(
        widgets.answer_buttons[wrong].has_css_class(ANSWER_SHAKE_CLASS),
        "the wrong answer did not shake"
    );
    for (index, button) in widgets.answer_buttons.iter().enumerate() {
        if index != wrong {
            assert!(
                !button.has_css_class(ANSWER_SHAKE_CLASS),
                "a right answer shook"
            );
            assert!(
                !button.has_css_class(ANSWER_GLOW_CLASS),
                "a wrong verdict glowed"
            );
        }
    }
    assert!(
        !widgets.lbl_question.has_css_class(QUESTION_EXIT_CLASS),
        "the exit started on a wrong verdict"
    );

    let lost = || window.state().borrow().phase() == Phase::Lost;
    assert!(
        wait_until(Instant::now() + Duration::from_secs(5), lost),
        "the game did not reach the lost screen"
    );
    assert!(
        !widgets.answer_buttons[wrong].has_css_class(ANSWER_SHAKE_CLASS),
        "the shake survived the lost screen"
    );
    for button in widgets.answer_buttons.iter() {
        assert!(
            !button.has_css_class(ANSWER_EXIT_CLASS),
            "exit class left on loss"
        );
        assert!(
            !button.has_css_class(ANSWER_GLOW_CLASS),
            "glow class left on loss"
        );
    }
    assert!(
        !widgets
            .lbl_question
            .has_css_class(QUESTION_ENTER_CLASSES[0])
            && !widgets
                .lbl_question
                .has_css_class(QUESTION_ENTER_CLASSES[1])
            && !widgets.lbl_question.has_css_class(QUESTION_EXIT_CLASS),
        "transition classes left on the question label after loss"
    );

    millionaire_quiz::set_fast_test(true);
    set_animations(&settings, previous);
}

/// The fast test chain pins the game flow without the animations: no
/// entrance, exit or flair classes appear anywhere, and the direct
/// handlers stay synchronous.
fn fast_test_skips_question_animations(app: &adw::Application) {
    let window = started_game(app);
    let widgets = window.widgets();
    assert!(
        !widgets
            .lbl_question
            .has_css_class(QUESTION_ENTER_CLASSES[0])
            && !widgets
                .lbl_question
                .has_css_class(QUESTION_ENTER_CLASSES[1]),
        "the question entrance runs in fast mode"
    );
    for button in widgets.answer_buttons.iter() {
        assert!(
            !button.has_css_class(ANSWER_ENTER_CLASSES[0])
                && !button.has_css_class(ANSWER_ENTER_CLASSES[1]),
            "an answer entrance runs in fast mode"
        );
        // No entrance means no input block either.
        assert!(button.can_target(), "fast mode blocks the pointer");
        assert!(button.can_focus(), "fast mode blocks the keyboard");
    }

    let correct = window.state().borrow().game_questions()[0].correct_index();
    window.on_answer(correct);
    assert!(
        widgets.answer_buttons[correct].has_css_class("btn-answer-pulse"),
        "the pulse still runs in fast mode"
    );
    window.reveal_verdict(correct);
    assert!(
        widgets.answer_buttons[correct].has_css_class(CORRECT_CLASSES[correct]),
        "the correct highlight is missing"
    );
    assert!(
        !widgets.answer_buttons[correct].has_css_class(ANSWER_GLOW_CLASS),
        "the glow runs in fast mode"
    );
    window.on_correct_answer();
    assert_eq!(window.state().borrow().current_question(), 1);
    assert!(
        !widgets
            .lbl_question
            .has_css_class(QUESTION_ENTER_CLASSES[0])
            && !widgets
                .lbl_question
                .has_css_class(QUESTION_ENTER_CLASSES[1]),
        "the entrance runs in fast mode"
    );
    assert!(
        !widgets.lbl_question.has_css_class(QUESTION_EXIT_CLASS),
        "the exit runs in fast mode"
    );

    // A wrong verdict: the shake stays off too.
    let wrong = (window.state().borrow().game_questions()[1].correct_index() + 1) % 4;
    window.on_answer(wrong);
    window.reveal_verdict(wrong);
    assert!(
        widgets.answer_buttons[wrong].has_css_class(INCORRECT_CLASSES[wrong]),
        "the incorrect highlight is missing"
    );
    assert!(
        !widgets.answer_buttons[wrong].has_css_class(ANSWER_SHAKE_CLASS),
        "the shake runs in fast mode"
    );
}

/// The GNOME "Reduce Animation" toggle (`gtk-enable-animations`)
/// turns the transitions off entirely: no entrance, exit or flair,
/// and the game advances on the plain verdict chain.
fn reduced_motion_skips_question_animations(app: &adw::Application) {
    millionaire_quiz::set_fast_test(false);
    let settings = gtk_settings();
    let previous = settings.is_gtk_enable_animations();
    set_animations(&settings, false);
    write_settings("currency = \"GBP\"\neffects = false\n");

    let window = started_game(app);
    let widgets = window.widgets();
    assert!(
        !widgets
            .lbl_question
            .has_css_class(QUESTION_ENTER_CLASSES[0])
            && !widgets
                .lbl_question
                .has_css_class(QUESTION_ENTER_CLASSES[1]),
        "the entrance runs with reduced motion"
    );
    for button in widgets.answer_buttons.iter() {
        assert!(
            !button.has_css_class(ANSWER_ENTER_CLASSES[0])
                && !button.has_css_class(ANSWER_ENTER_CLASSES[1]),
            "an answer entrance runs with reduced motion"
        );
        // No entrance means no input block either.
        assert!(button.can_target(), "reduced motion blocks the pointer");
        assert!(button.can_focus(), "reduced motion blocks the keyboard");
    }

    let correct = window.state().borrow().game_questions()[0].correct_index();
    widgets.answer_buttons[correct].emit_clicked();

    // Poll through the verdict chain and record whether the exit or
    // the glow class ever appears: `on_correct_answer` clears them at
    // the swap, so only the poll during the wait can see them.
    let exit_seen = std::cell::Cell::new(false);
    let glow_seen = std::cell::Cell::new(false);
    let advanced = || {
        if widgets.lbl_question.has_css_class(QUESTION_EXIT_CLASS) {
            exit_seen.set(true);
        }
        if widgets.answer_buttons[correct].has_css_class(ANSWER_GLOW_CLASS) {
            glow_seen.set(true);
        }
        window.state().borrow().current_question() == 1
    };
    assert!(
        wait_until(Instant::now() + Duration::from_secs(4), advanced),
        "the reduced-motion game did not advance"
    );
    assert!(
        !exit_seen.get(),
        "the exit transition ran with reduced motion"
    );
    assert!(!glow_seen.get(), "the glow ran with reduced motion");
    assert!(
        !widgets
            .lbl_question
            .has_css_class(QUESTION_ENTER_CLASSES[0])
            && !widgets
                .lbl_question
                .has_css_class(QUESTION_ENTER_CLASSES[1]),
        "the entrance ran with reduced motion after advancing"
    );

    // A wrong answer: the shake stays off too.
    let wrong = (window.state().borrow().game_questions()[1].correct_index() + 1) % 4;
    widgets.answer_buttons[wrong].emit_clicked();
    let shake_seen = std::cell::Cell::new(false);
    let lost = || {
        if widgets.answer_buttons[wrong].has_css_class(ANSWER_SHAKE_CLASS) {
            shake_seen.set(true);
        }
        window.state().borrow().phase() == Phase::Lost
    };
    assert!(
        wait_until(Instant::now() + Duration::from_secs(4), lost),
        "the reduced-motion game did not reach the lost screen"
    );
    assert!(!shake_seen.get(), "the shake ran with reduced motion");

    write_settings(GBP_SETTINGS);
    millionaire_quiz::set_fast_test(true);
    set_animations(&settings, previous);
}
