//! The audio behaviour: music, effects, applause, the lose
//! trumpet and the win celebration.

mod common;
use gtk::prelude::*;

use common::{
    GBP_SETTINGS, SCENARIO_FAILURES, expect_playing, init, run_scenario, settings_path, silent_run,
    started_game, test_app, wait_until, write_settings,
};
use millionaire_quiz::questions::GAME_QUESTION_COUNT;
use millionaire_quiz::window::{MillionaireQuizWindow, Phase};
use std::time::{Duration, Instant};

#[test]
fn gameplay_sounds_scenarios() {
    // Held for the whole test: the guard removes the scratch dir on
    // drop, so a failing run leaves nothing behind.
    let _scratch = init("gameplay-sounds");
    let app = test_app();

    run_scenario(
        &app,
        "wrong_answers_play_the_lose_trumpet",
        wrong_answers_play_the_lose_trumpet,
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
        "the_settings_panel_switches_drive_the_preferences",
        the_settings_panel_switches_drive_the_preferences,
    );
    run_scenario(
        &app,
        "a_muted_game_skips_the_applause_waits",
        a_muted_game_skips_the_applause_waits,
    );
    run_scenario(
        &app,
        "each_play_builds_a_fresh_media_stream",
        each_play_builds_a_fresh_media_stream,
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
    // Wait the entrance out before clicking, like a real player: the
    // game refuses to lock an answer while the stagger runs.
    assert!(
        wait_until(Instant::now() + Duration::from_secs(2), || !window
            .entrance_open()),
        "the entrance did not finish"
    );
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
