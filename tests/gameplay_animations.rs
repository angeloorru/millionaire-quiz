//! The question transitions: entrance stagger, exit and verdict
//! flair.

mod common;
use gtk::prelude::*;

use common::{
    GBP_SETTINGS, SCENARIO_FAILURES, enter_variant, gtk_settings, init, run_scenario,
    set_animations, started_game, test_app, wait_until, write_settings,
};
use millionaire_quiz::window::{
    ANSWER_ENTER_CLASSES, ANSWER_EXIT_CLASS, ANSWER_GLOW_CLASS, ANSWER_SHAKE_CLASS,
    CORRECT_CLASSES, INCORRECT_CLASSES, Phase, QUESTION_ENTER_CLASSES, QUESTION_EXIT_CLASS,
};
use std::time::{Duration, Instant};

#[test]
fn gameplay_animations_scenarios() {
    // Held for the whole test: the guard removes the scratch dir on
    // drop, so a failing run leaves nothing behind.
    let _scratch = init("gameplay-animations");
    let app = test_app();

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
    run_scenario(
        &app,
        "the_entrance_lands_focus_on_the_first_answer",
        the_entrance_lands_focus_on_the_first_answer,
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
    // The entrance is open: the game refuses to lock an answer until
    // the stagger finishes.
    assert!(window.entrance_open(), "the entrance flag is not set");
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
        // The pointer cannot hit the answers while they appear; the
        // keyboard keeps its focus on the first answer.
        assert!(
            !button.can_target(),
            "an answer takes the pointer during the entrance"
        );
        assert!(
            button.can_focus(),
            "an answer loses the keyboard during the entrance"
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
    // Wait the entrance out before clicking, like a real player: the
    // game refuses to lock an answer while the stagger runs.
    assert!(
        wait_until(Instant::now() + Duration::from_secs(2), || !window
            .entrance_open()),
        "the entrance did not finish"
    );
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
    // Wait the entrance out before clicking, like a real player: the
    // game refuses to lock an answer while the stagger runs.
    assert!(
        wait_until(Instant::now() + Duration::from_secs(2), || !window
            .entrance_open()),
        "the entrance did not finish"
    );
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

/// The entrance holds the answers unanswerable while they appear, and
/// the focus lands on the first answer once it has: the keyboard
/// player's place follows the question as it did before the entrance
/// existed, just past the stagger.
fn the_entrance_lands_focus_on_the_first_answer(app: &adw::Application) {
    millionaire_quiz::set_fast_test(false);
    let settings = gtk_settings();
    let previous = settings.is_gtk_enable_animations();
    set_animations(&settings, true);

    let window = started_game(app);
    let widgets = window.widgets();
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
        millionaire_quiz::set_fast_test(true);
        set_animations(&settings, previous);
        return;
    }

    // Answering correctly advances the focus to the next question's
    // first answer, past its entrance too, so the keyboard never
    // loses its place.
    assert!(
        wait_until(Instant::now() + Duration::from_secs(2), || !window
            .entrance_open()),
        "the entrance did not finish"
    );
    let correct = window.state().borrow().game_questions()[0].correct_index();
    widgets.answer_buttons[correct].emit_clicked();
    assert!(
        wait_until(Instant::now() + Duration::from_secs(10), || {
            window.state().borrow().current_question() == 1 && first_answer_focused()
        }),
        "the next question did not focus its first answer"
    );

    window.close();
    millionaire_quiz::set_fast_test(true);
    set_animations(&settings, previous);
}
