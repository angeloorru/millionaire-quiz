//! The game state and flow: questions, answers, verdicts, lifelines and
//! the welcome, win and lose screens.

use adw::prelude::*;
use gtk::glib;
use std::time::Duration;

use crate::questions::{Question, answer_index, format_audience_answer, game_questions};
use crate::window::MillionaireQuizWindow;

pub const CORRECT_CLASSES: [&str; 4] = [
    "btn-answer-a-correct",
    "btn-answer-b-correct",
    "btn-answer-c-correct",
    "btn-answer-d-correct",
];

pub const INCORRECT_CLASSES: [&str; 4] = [
    "btn-answer-a-incorrect",
    "btn-answer-b-incorrect",
    "btn-answer-c-incorrect",
    "btn-answer-d-incorrect",
];

/// The entrance animation classes for the question and the answers.
/// Each has two variants with identical keyframes in `style.css`: the
/// flow alternates them per question, because GTK only restarts a CSS
/// animation when its animation-name changes (a same-named animation
/// from the previous style is reused with its old start time, and the
/// next question is applied in the same main-loop iteration as the
/// reset). Keep in sync with `style.css`.
pub const QUESTION_ENTER_CLASSES: [&str; 2] = ["question-enter-1", "question-enter-2"];
pub const ANSWER_ENTER_CLASSES: [&str; 2] = ["btn-answer-enter-1", "btn-answer-enter-2"];
pub const QUESTION_EXIT_CLASS: &str = "question-exit";
pub const ANSWER_EXIT_CLASS: &str = "btn-answer-exit";
pub const ANSWER_GLOW_CLASS: &str = "btn-answer-glow";
pub const ANSWER_SHAKE_CLASS: &str = "btn-answer-shake";

/// How long the exit transition runs before `on_correct_answer` swaps
/// the next question in: a little past the 0.15s exit animation in
/// `style.css`, so the slide has finished (its forwards fill holding
/// the board invisible) before the texts change.
const QUESTION_EXIT_MS: u64 = 180;

/// How long an entrance takes before the answers become answerable:
/// a little past the last answer's stagger slot (0.36s delay + 0.26s
/// animation) in `style.css`. Until then the buttons steer no input
/// (`can-target` off for the pointer, `can-focus` off for the
/// keyboard): a click or an Enter cannot lock an answer whose text
/// has not appeared yet.
const QUESTION_ENTER_MS: u64 = 650;

/// Which screen the game shows: the phase drives the visible stack page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Phase {
    #[default]
    Welcome,
    Playing,
    Won,
    Lost,
    WalkedAway,
}

impl Phase {
    /// The `GtkStack` page name of the phase.
    pub fn page_name(self) -> &'static str {
        match self {
            Phase::Welcome => "welcome",
            Phase::Playing => "game",
            Phase::Won => "won",
            Phase::Lost => "lost",
            Phase::WalkedAway => "walked-away",
        }
    }
}

/// Mutable game state: the current question, whether the game is
/// locked, the phase, and the question set of the running game. The
/// fields are private: the state changes only through its methods, so
/// every transition goes through one place.
#[derive(Default)]
pub struct GameState {
    current_question: usize,
    game_locked: bool,
    phase: Phase,
    /// The questions of the running game, sampled from the bank at
    /// `start_game`.
    game_questions: Vec<Question>,
}

/// The answer clock for the question at `index` in a game of
/// `question_count` questions, in seconds - the UK 2010 clock format:
/// 15 for the first five questions, 30 until the final five, which
/// are untimed. The clock bands follow the ladder position, not the
/// questions, so sampling or reordering the bank cannot move them.
/// Public (doc-hidden) for the tests.
#[doc(hidden)]
pub fn time_limit(index: usize, question_count: usize) -> Option<u64> {
    let final_five = question_count.saturating_sub(5);
    if index < 5 {
        Some(15)
    } else if index < final_five {
        Some(30)
    } else {
        None
    }
}

impl GameState {
    pub fn current_question(&self) -> usize {
        self.current_question
    }

    /// Jump to `index`, for the tests that set up a game part-way
    /// through the question list.
    pub fn set_current_question(&mut self, index: usize) {
        self.current_question = index;
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn set_phase(&mut self, phase: Phase) {
        self.phase = phase;
    }

    /// The questions of the running game.
    pub fn game_questions(&self) -> &[Question] {
        &self.game_questions
    }

    /// The current question, when the game has one: an empty or
    /// out-of-range question list is a logic error the game must
    /// survive, so the callers warn and bail instead of panicking.
    pub fn current_question_data(&self) -> Option<&Question> {
        self.game_questions.get(self.current_question)
    }

    /// Replace the question set, when a new game starts.
    pub fn set_game_questions(&mut self, questions: Vec<Question>) {
        self.game_questions = questions;
    }

    pub fn is_locked(&self) -> bool {
        self.game_locked
    }

    pub fn lock(&mut self) {
        self.game_locked = true;
    }

    pub fn unlock(&mut self) {
        self.game_locked = false;
    }

    pub fn advance(&mut self) {
        self.current_question += 1;
    }

    pub fn is_last_question(&self) -> bool {
        self.current_question < self.game_questions.len()
            && self.current_question + 1 == self.game_questions.len()
    }

    /// Back to question 1, game unlocked.
    pub fn reset(&mut self) {
        self.current_question = 0;
        self.game_locked = false;
    }
}

impl MillionaireQuizWindow {
    /// The Help menu's "How to Play" entry: show the rules page.
    /// Mid-game the running game is suspended, not abandoned - the
    /// phase stays `Playing`, the board keeps its state, and the
    /// welcome button reads Continue, returning to the board on
    /// click. From the welcome screen or a finished game the button
    /// reads Start and begins a new game as usual.
    pub(crate) fn show_how_to_play(&self) {
        let widgets = self.widgets();
        let playing = self.state().borrow().phase() == Phase::Playing;
        widgets
            .btn_start
            .set_label(if playing { "Continue" } else { "Start" });
        // The burger menu entry shows the extra notes about the
        // currency choice and the questions file; the plain start page
        // does not.
        widgets.set_details_visible(true);
        if playing {
            // Suspend: change the page only, leaving the game state
            // (and any pending verdict timer) untouched. The clock
            // freezes while the board is hidden and resumes from
            // `set_phase(Playing)` on Continue.
            widgets.timer.pause();
            widgets
                .stack
                .set_visible_child_name(Phase::Welcome.page_name());
        } else {
            self.set_phase(Phase::Welcome);
        }
    }

    /// The Settings panel opened (`open`) or closed: the clock
    /// freezes while the panel covers the game, like the How to Play
    /// suspension. A no-op outside the playing phase, on the untimed
    /// questions and while an answer is pending (the clock is stopped
    /// then). Public (doc-hidden) for the tests.
    #[doc(hidden)]
    pub fn set_settings_open(&self, open: bool) {
        if self.state().borrow().phase() != Phase::Playing {
            return;
        }
        if open {
            self.widgets().timer.pause();
        } else {
            self.widgets().timer.resume();
        }
    }

    /// The Start button's shared behaviour (welcome and statistics
    /// pages): mid-game it reads Continue and returns to the
    /// suspended game; otherwise it begins a new game.
    pub(crate) fn start_or_continue(&self) {
        if self.state().borrow().phase() == Phase::Playing {
            self.set_phase(Phase::Playing);
        } else {
            self.start_game();
        }
    }

    /// The burger menu's Statistics entry: show the stats page with
    /// fresh rows. Mid-game the game suspends like How to Play
    /// (Continue returns to it); from anywhere else Start begins a
    /// new game.
    pub(crate) fn show_statistics(&self) {
        let widgets = self.widgets();
        let playing = self.state().borrow().phase() == Phase::Playing;
        let label = if playing { "Continue" } else { "Start" };
        widgets.btn_start.set_label(label);
        widgets.stats.btn_start.set_label(label);
        if playing {
            widgets.timer.pause();
        }
        widgets.refresh_statistics();
        widgets.stack.set_visible_child_name("stats");
        // The stats page's primary control: Start (or Continue, back
        // from a suspended game).
        let _ = widgets.stats.btn_start.grab_focus();
    }

    /// Switch to `phase`: record it in the state and show its page.
    pub(crate) fn set_phase(&self, phase: Phase) {
        // A finished game commits its statistics exactly once: the
        // terminal phases only count when they end a running game,
        // so a repeated terminal call cannot double-count.
        if self.state().borrow().phase() == Phase::Playing
            && matches!(phase, Phase::Won | Phase::Lost | Phase::WalkedAway)
        {
            let won = phase == Phase::Won;
            crate::stats::update(|stats| stats.game_finished(won));
            crate::stats::save_stats();
        }
        if phase == Phase::Playing {
            // Back from the suspended rules page: the clock resumes
            // where it froze (a no-op when it was not paused).
            self.widgets().timer.resume();
        }
        // Leaving the game screen abandons any pending verdict chain:
        // the How to Play menu works while an answer is pending, and
        // its timer must not resolve against a later board. The
        // terminal phases are reached from the chain's last callback,
        // so no timer is pending there and the cancel is a no-op.
        if phase != Phase::Playing {
            self.cancel_pending_timer();
            // A pending exit dies with its timer: take the transition
            // classes off the board so nothing stale (an invisible
            // question) is left behind.
            self.clear_transition_classes();
        }
        self.state().borrow_mut().set_phase(phase);
        // The burger menu's Music and Effects entries work on the
        // welcome screen and while a game runs; on the end screens
        // they are insensitive.
        let audible = phase == Phase::Playing || phase == Phase::Welcome;
        self.music_toggle().set_enabled(audible);
        self.effects_toggle().set_enabled(audible);
        // The per-page music: the start screen and the game each
        // carry their own saved switch (start screen on, game off
        // until picked), and the menu entry mirrors the current page.
        // The end screens keep whatever the game left playing.
        if let Some(music) = match phase {
            Phase::Welcome => Some(self.music_preference().unwrap_or(true)),
            Phase::Playing => Some(self.game_music_preference().unwrap_or(false)),
            _ => None,
        } {
            self.widgets().music.set_muted(!music);
            self.music_toggle().set_state(&music.to_variant());
        }
        self.widgets()
            .set_welcome_sensitive(phase != Phase::Playing);
        // Leaving the rules page (Start, Continue, an end screen)
        // drops the How to Play notes again; `show_how_to_play`
        // re-shows them. The Welcome phase keeps whatever is shown,
        // because How to Play itself lands there.
        if phase != Phase::Welcome {
            self.widgets().set_details_visible(false);
        }
        self.widgets()
            .stack
            .set_visible_child_name(phase.page_name());
        // Keyboard users land on the page's primary control: the
        // first answer on the board, Play Again on an end screen.
        // The grab is a no-op when the target cannot take focus yet.
        match phase {
            Phase::Playing => {
                let _ = self.widgets().answer_buttons[0].grab_focus();
            }
            Phase::Won => {
                let _ = self.widgets().won.play_again.grab_focus();
            }
            Phase::Lost => {
                let _ = self.widgets().lost.play_again.grab_focus();
            }
            Phase::WalkedAway => {
                let _ = self.widgets().walked_away.play_again.grab_focus();
            }
            // The welcome page's primary control: keyboard users land
            // on Start (or Continue, back from a finished game).
            Phase::Welcome => {
                let _ = self.widgets().btn_start.grab_focus();
            }
        }
    }

    /// The prize a wrong answer pays: the highest cleared safe haven,
    /// or £0 when none was reached. A `failed` index past the list
    /// counts every question as cleared, so the game survives a
    /// corrupted state.
    fn kept_prize(game_questions: &[Question], failed: usize) -> String {
        game_questions[..failed.min(game_questions.len())]
            .iter()
            .rev()
            .find(|question| question.milestone)
            .map(|question| question.money_earned_if_answered.clone())
            .unwrap_or_else(|| "£0".to_owned())
    }

    fn answer_button(&self, letter: char) -> &gtk::Button {
        &self.widgets().answer_buttons[answer_index(letter)]
    }

    /// Whether the question transitions (entrance, exit, verdict flair)
    /// run: off in the fast test chain (which pins the game flow without
    /// them) and when the desktop asks for no animations.
    /// `gtk-enable-animations` is what the GNOME "Reduce Animation"
    /// toggle turns off. Read at each transition, so changing the setting
    /// applies to the next question.
    fn animations_enabled() -> bool {
        !crate::fast_test()
            && gtk::Settings::default().is_some_and(|settings| settings.is_gtk_enable_animations())
    }

    /// Run `action` on the window after `ms` milliseconds. The source
    /// is recorded so an abandoned game can cancel it before it fires
    /// into the next one (see `cancel_pending_timer`). A fast test run
    /// (see `set_fast_test`) shrinks the delay to 10ms: the chain is
    /// still a real timeout source, only the wait changes.
    fn after(&self, ms: u64, action: impl FnOnce(&Self) + 'static) {
        let ms = if crate::fast_test() { 10 } else { ms };
        let window = self.downgrade();
        let id = glib::timeout_add_local_once(Duration::from_millis(ms), move || {
            if let Some(window) = window.upgrade() {
                // The source has fired and destroyed itself: forget
                // it before running the action, so a later cancel
                // cannot try to remove a source that no longer
                // exists (`SourceId::remove` panics on that).
                window.pending_timer().borrow_mut().take();
                action(&window);
            }
        });
        *self.pending_timer().borrow_mut() = Some(id);
    }

    /// Drop the pending verdict timer, if any. The chain schedules one
    /// source at a time (answer click, then verdict, then the exit
    /// step), so a single source id tracks it. Only a source still in
    /// the context is removed: a fired source has already destroyed
    /// itself, and `SourceId::remove` panics on a source that no
    /// longer exists.
    fn cancel_pending_timer(&self) {
        let id = self.pending_timer().borrow_mut().take();
        if let Some(id) = id {
            let context = glib::MainContext::default();
            if context.find_source_by_id(&id).is_some() {
                id.remove();
            }
        }
    }

    pub(crate) fn start_game(&self) {
        // Clear the win screen's celebration from a previous game.
        self.remove_css_class("bg-sparks");
        self.widgets().confetti.stop();
        self.widgets().win_sound.stop();
        // A game abandoned through the How to Play menu leaves board
        // state behind: 50/50-hidden answers, lifeline text and a
        // pending verdict timer. The new game starts from a clean
        // board, whatever way the previous one ended.
        self.cancel_pending_timer();
        self.widgets().timer.stop();
        self.reset_view();

        let widgets = self.widgets();
        // Start and Play Again both begin here: a saved-on game music
        // preference restarts the track with the game. A never-picked
        // one keeps the start screen's music off during the game, so
        // the start leaves the muting to `set_phase` below.
        if self.game_music_preference() == Some(true) {
            widgets.music.play();
        }
        let selected = game_questions();
        widgets.set_ladder(&selected, self.currency());

        let mut state = self.state().borrow_mut();
        state.reset();
        state.set_game_questions(selected);
        drop(state);

        widgets.btn_fifty_fifty.set_visible(true);
        widgets.btn_call.set_visible(true);
        widgets.btn_audience.set_visible(true);

        widgets.lbl_money.set_text(&self.currency().swap("£0"));
        self.show_current_question();
        self.set_phase(Phase::Playing);
    }

    /// Start a fresh game from the won or lost screen. `start_game`
    /// already resets the board.
    pub(crate) fn restart_game(&self) {
        self.start_game();
    }

    fn show_current_question(&self) {
        let widgets = self.widgets();
        // The applause of the previous answer ends with it: the next
        // question starts in silence apart from the music.
        widgets.well_done_sound.stop();
        widgets.well_done_full_sound.stop();
        let state = self.state().borrow();
        // Every shown question is a ladder position reached.
        crate::stats::update(|stats| stats.question_shown(state.current_question() as u64 + 1));
        let current = state.current_question();
        let Some(question) = state.current_question_data() else {
            drop(state);
            glib::g_warning!(crate::APPLICATION_ID, "no question at rung {current}");
            return;
        };

        let currency = self.currency();
        widgets
            .lbl_question
            .set_text(&currency.swap(&question.question));
        for (label, answer) in widgets.answer_labels.iter().zip(&question.answers) {
            label.set_text(&currency.swap(answer));
        }
        // The buttons announce their letter and answer to assistive
        // technology: the composite child (letter badge plus label)
        // has no single readable name of its own.
        for (button, (letter, answer)) in widgets
            .answer_buttons
            .iter()
            .zip(widgets.letter_labels().iter().zip(&question.answers))
        {
            button.update_property(&[gtk::accessible::Property::Label(&format!(
                "{}: {}",
                letter.text(),
                currency.swap(answer)
            ))]);
        }

        // Highlight the current rung of the money ladder.
        let ladder = widgets.lbl_ladder.borrow();
        for (index, label) in ladder.iter().enumerate() {
            if state.game_questions().len() - 1 - index == current {
                label.add_css_class("current");
            } else {
                label.remove_css_class("current");
            }
        }

        // The answer clock for this question: 15 or 30 seconds by
        // ladder position, nothing on the untimed final five.
        match time_limit(current, state.game_questions().len()) {
            Some(seconds) => widgets.timer.start(seconds),
            None => widgets.timer.stop(),
        }

        // The new question's first answer takes focus, so a keyboard
        // player is ready to answer right away. A no-op while the
        // board is still hidden: `start_game` runs this before the
        // page switch, which `set_phase` covers instead.
        widgets.answer_buttons[0].grab_focus();

        // The entrance: the question then the answers slide and fade
        // in, staggered by the CSS delay on each btn-answer-a..d. The
        // clock above has already started; the entrance is short
        // enough not to matter. The variant alternates per entrance
        // so the animation restarts even when GTK sees no style change
        // between questions.
        if Self::animations_enabled() {
            let variant = self.next_enter_variant();
            widgets
                .lbl_question
                .add_css_class(QUESTION_ENTER_CLASSES[variant]);
            // The answers are invisible until their stagger slot comes:
            // hold them unanswerable for the entrance, so a click or
            // an Enter on the focused first answer cannot lock an
            // answer whose text has not appeared yet. Only the input
            // steering flags change: unlike sensitivity, `can-target`
            // and `can-focus` carry no theme styling, so the entrance
            // looks exactly the same.
            for button in &widgets.answer_buttons {
                button.set_can_target(false);
                button.set_can_focus(false);
                button.add_css_class(ANSWER_ENTER_CLASSES[variant]);
            }
            // Drop the focus left on the previous question's answer:
            // GTK would otherwise move it off the now-unfocusable
            // button onto a lifeline or Walk Away, which Enter could
            // trigger mid-entrance.
            widgets.board.set_focus_child(None::<&gtk::Widget>);
            // The finish runs on its own clock, deliberately outside
            // the `after` slot: the entrance is a view concern, and
            // the verdict chain keeps its single-slot invariant. The
            // weak window and the question index make a stale source
            // a no-op after a restart.
            let window = self.downgrade();
            let _ =
                glib::timeout_add_local_once(Duration::from_millis(QUESTION_ENTER_MS), move || {
                    if let Some(window) = window.upgrade() {
                        window.finish_entrance(current);
                    }
                });
        }
    }

    /// The entrance stagger is over: the answers become answerable and
    /// the first one takes focus. A no-op when the board has moved on
    /// (a stale source from an abandoned question) or the game is no
    /// longer playing.
    fn finish_entrance(&self, question: usize) {
        let state = self.state().borrow();
        if state.current_question() != question || state.phase() != Phase::Playing {
            return;
        }
        drop(state);
        let widgets = self.widgets();
        for button in &widgets.answer_buttons {
            button.set_can_target(true);
            button.set_can_focus(true);
        }
        let _ = widgets.answer_buttons[0].grab_focus();
    }

    /// Clear the highlight classes and restore hidden widgets, readying
    /// the board for the next question. The pulse goes too: a game
    /// abandoned while the verdict is pending leaves it behind, and
    /// nothing will run the verdict that removes it.
    fn reset_view(&self) {
        let widgets = self.widgets();
        self.clear_transition_classes();
        for (index, button) in widgets.answer_buttons.iter().enumerate() {
            button.remove_css_class(CORRECT_CLASSES[index]);
            button.remove_css_class(INCORRECT_CLASSES[index]);
            button.remove_css_class("btn-answer-pulse");
        }
        widgets.lbl_lifeline_answer.set_visible(false);
        for button in &widgets.answer_buttons {
            button.set_visible(true);
        }
    }

    /// Clear the question transition classes: entrance, exit and
    /// verdict flair on the question label and the answer buttons.
    /// Cleared before the next phase is applied, so each widget never
    /// wears two animation classes at once.
    fn clear_transition_classes(&self) {
        let widgets = self.widgets();
        widgets.lbl_question.remove_css_class(QUESTION_EXIT_CLASS);
        for class in QUESTION_ENTER_CLASSES {
            widgets.lbl_question.remove_css_class(class);
        }
        for button in &widgets.answer_buttons {
            for class in [
                ANSWER_ENTER_CLASSES[0],
                ANSWER_ENTER_CLASSES[1],
                ANSWER_EXIT_CLASS,
                ANSWER_GLOW_CLASS,
                ANSWER_SHAKE_CLASS,
            ] {
                button.remove_css_class(class);
            }
        }
    }

    // An answer button was clicked: lock the game, play the click sound,
    // pulse the button and reveal the verdict after 1500ms.
    #[doc(hidden)]
    pub fn on_answer(&self, index: usize) {
        let mut state = self.state().borrow_mut();
        if state.is_locked() {
            return;
        }
        state.lock();
        let Some(question) = state.current_question_data() else {
            glib::g_warning!(
                crate::APPLICATION_ID,
                "an answer was locked without a current question"
            );
            state.unlock();
            return;
        };
        let correct = question.correct_index() == index;
        let last = state.is_last_question();
        let milestone = question.milestone;
        drop(state);

        let widgets = self.widgets();
        // The clock stops the moment an answer is locked in.
        widgets.timer.stop();
        // The click ends the entrance: the remaining answers appear at
        // once and the pulse replaces the entrance as the clicked
        // button's animation (also drops any stale transition class).
        self.clear_transition_classes();
        widgets.answer_buttons[index].add_css_class("btn-answer-pulse");
        widgets.answer_sound.play();
        // The applause fires the moment the verdict turns green:
        // prepare its pipeline during the pulse wait so the first
        // audible sample lands with the reveal. A safe haven earns
        // the full applause.
        if correct && !last {
            if milestone {
                widgets.well_done_full_sound.prepare();
            } else {
                widgets.well_done_sound.prepare();
            }
        }

        self.after(1500, move |window| window.reveal_verdict(index));
    }

    #[doc(hidden)]
    pub fn reveal_verdict(&self, index: usize) {
        let widgets = self.widgets();
        let button = &widgets.answer_buttons[index];
        button.remove_css_class("btn-answer-pulse");
        // The verdict replaces every earlier animation state, whatever
        // way the verdict was reached (the tests call this directly,
        // so the click that cleared the entrance may not have run).
        self.clear_transition_classes();

        let state = self.state().borrow();
        let Some(question) = state.current_question_data() else {
            drop(state);
            glib::g_warning!(
                crate::APPLICATION_ID,
                "a verdict landed without a current question"
            );
            return;
        };
        let is_correct = question.correct_index() == index;
        // The verdict is the single point that counts an answer:
        // timeouts never reach it, and the tests drive
        // `on_correct_answer` directly to pin that. A levelled
        // question also counts toward its tier; an unlevelled one
        // adds no tier entry.
        let tier = question.tier();
        crate::stats::update(|stats| {
            stats.answer_verdict(is_correct);
            if let Some(tier) = tier {
                stats.tier_result(tier.name(), is_correct);
            }
        });

        if is_correct {
            button.add_css_class(CORRECT_CLASSES[index]);
            if Self::animations_enabled() {
                button.add_css_class(ANSWER_GLOW_CLASS);
            }
            // The crowd cheer covers the final correct answer, so the
            // applause only plays mid-ladder. A cleared safe haven
            // earns the full four-second applause; anything else the
            // 2.2s clip with its baked fade-out. The next question
            // waits the clip out, so the stop lands on silence.
            //
            // The waits only bind while the effects play: a muted
            // game keeps a short beat instead, so the green flash
            // still registers but the game moves on.
            let (short_delay, full_delay) = if self.effects_enabled() {
                (2200, 4000)
            } else {
                (800, 800)
            };
            let delay = if state.is_last_question() {
                short_delay
            } else if question.milestone {
                widgets.well_done_full_sound.play();
                full_delay
            } else {
                widgets.well_done_sound.play();
                short_delay
            };
            self.after(delay, MillionaireQuizWindow::after_correct_verdict);
        } else {
            button.add_css_class(INCORRECT_CLASSES[index]);
            if Self::animations_enabled() {
                button.add_css_class(ANSWER_SHAKE_CLASS);
            }
            widgets.wrong_answer_sound.play();
            self.after(1000, MillionaireQuizWindow::on_wrong_answer);
        }
    }

    #[doc(hidden)]
    pub fn on_correct_answer(&self) {
        let widgets = self.widgets();
        let mut state = self.state().borrow_mut();

        let Some(money) = state
            .current_question_data()
            .map(|question| question.money_earned_if_answered.clone())
        else {
            drop(state);
            glib::g_warning!(
                crate::APPLICATION_ID,
                "the game advanced past its question list"
            );
            return;
        };
        widgets.lbl_money.set_text(&self.currency().swap(&money));

        if state.is_last_question() {
            drop(state);
            self.show_win_screen();
            return;
        }

        state.advance();
        state.unlock();
        drop(state);

        self.reset_view();
        self.show_current_question();
    }

    /// The correct verdict's wait is over: slide the answered question
    /// out, then swap the next one in through `on_correct_answer`.
    /// The last question wins straight away (the win screen has its
    /// own celebration), and with animations off there is no exit to
    /// wait for. The exit's `after` is scheduled from inside the fired
    /// callback: `after` has already taken the old source id, so the
    /// single pending-timer slot stays consistent, and a phase change
    /// during the exit cancels it (see `set_phase`).
    fn after_correct_verdict(&self) {
        let non_last = !self.state().borrow().is_last_question();
        if non_last && Self::animations_enabled() {
            let widgets = self.widgets();
            self.clear_transition_classes();
            widgets.lbl_question.add_css_class(QUESTION_EXIT_CLASS);
            for button in &widgets.answer_buttons {
                button.add_css_class(ANSWER_EXIT_CLASS);
            }
            self.after(QUESTION_EXIT_MS, MillionaireQuizWindow::on_correct_answer);
            return;
        }
        self.on_correct_answer();
    }

    /// The shared tail of a loss: clear the board, show the lost
    /// screen with `message` in the display currency, and end the
    /// game. `message` is canonical (the prize inside starts with £);
    /// the swap happens exactly here.
    fn lose(&self, message: &str) {
        self.reset_view();
        self.widgets()
            .lost
            .message
            .set_text(&self.currency().swap(message));
        self.set_phase(Phase::Lost);
    }

    #[doc(hidden)]
    pub fn on_wrong_answer(&self) {
        // The show pays the highest cleared safe haven.
        let state = self.state().borrow();
        let prize = Self::kept_prize(state.game_questions(), state.current_question());
        drop(state);

        self.lose(&format!("Game over. You leave with {prize}."));
    }

    /// The clock hit zero: the UK clock format treats running out of
    /// time as a wrong answer, so the prize is the highest cleared
    /// safe haven.
    #[doc(hidden)]
    pub fn on_timeout(&self) {
        let mut state = self.state().borrow_mut();
        if state.is_locked() {
            return;
        }
        state.lock();
        drop(state);

        self.widgets().timer.stop();
        // Running out of time counts as a wrong answer, so it gets
        // the same sting.
        self.widgets().wrong_answer_sound.play();

        let state = self.state().borrow();
        let prize = Self::kept_prize(state.game_questions(), state.current_question());
        drop(state);

        self.lose(&format!("Time's up. You leave with {prize}."));
    }

    /// Walk away before answering the current question: the game ends
    /// and the player keeps the prize of the last correct answer, or
    /// £0 when no question was answered yet.
    #[doc(hidden)]
    pub fn walk_away(&self) {
        let mut state = self.state().borrow_mut();
        if state.is_locked() {
            return;
        }
        let prize = match state.current_question() {
            0 => "£0".to_owned(),
            index => match state.game_questions().get(index - 1) {
                Some(question) => question.money_earned_if_answered.clone(),
                None => {
                    glib::g_warning!(
                        crate::APPLICATION_ID,
                        "walk-away landed past the question list"
                    );
                    return;
                }
            },
        };
        let empty_handed = state.current_question() == 0;
        state.lock();
        drop(state);

        let widgets = self.widgets();
        widgets.timer.stop();
        self.reset_view();
        // Walking away with nothing gets the lose trumpet; walking
        // away with winnings gets the full applause.
        if empty_handed {
            widgets.wrong_answer_sound.play();
        } else {
            widgets.well_done_full_sound.play();
        }
        widgets.walked_away.message.set_text(
            &self
                .currency()
                .swap(&format!("You walk away with {prize}.")),
        );
        self.set_phase(Phase::WalkedAway);
    }

    fn show_win_screen(&self) {
        self.add_css_class("bg-sparks");

        let widgets = self.widgets();
        // The crowd cheer and the confetti behind the won panel,
        // sized for the board's current scale.
        widgets.win_sound.play();
        widgets.confetti.start(widgets.font_scale());
        // The win message overlaps the lifeline answer area, so any
        // lingering phone/audience text must go.
        widgets.lbl_lifeline_answer.set_visible(false);
        // The prize is whatever the last question in the set pays out
        // custom question files may not end at £1 million.
        let state = self.state().borrow();
        let prize = state
            .game_questions()
            .last()
            .map(|question| question.money_earned_if_answered.clone())
            .unwrap_or_else(|| "£0".to_owned());
        widgets.won.message.set_text(&self.currency().swap(&format!(
            "Congratulations! You have won {prize}, don't spend it all at once."
        )));
        drop(state);
        self.set_phase(Phase::Won);
    }

    /// Whether a lifeline can be used right now: the game must not be
    /// locked. Using one restarts the clock (a no-op on the untimed
    /// final five) and plays the tap.
    fn begin_lifeline(&self) -> bool {
        if self.state().borrow().is_locked() {
            return false;
        }
        self.widgets().timer.restart();
        self.widgets().lifeline_sound.play();
        true
    }

    #[doc(hidden)]
    pub fn use_call_lifeline(&self) {
        if !self.begin_lifeline() {
            return;
        }
        crate::stats::update(|stats| stats.lifeline_used(crate::stats::Lifeline::Call));

        let state = self.state().borrow();
        let Some(question) = state.current_question_data() else {
            drop(state);
            glib::g_warning!(
                crate::APPLICATION_ID,
                "a lifeline fired without a current question"
            );
            return;
        };
        self.show_lifeline_text(
            &self.widgets().btn_call,
            question.lifeline_call_answer.as_str(),
        );
    }

    #[doc(hidden)]
    pub fn use_audience_lifeline(&self) {
        if !self.begin_lifeline() {
            return;
        }
        crate::stats::update(|stats| stats.lifeline_used(crate::stats::Lifeline::Audience));

        let state = self.state().borrow();
        let Some(question) = state.current_question_data() else {
            drop(state);
            glib::g_warning!(
                crate::APPLICATION_ID,
                "a lifeline fired without a current question"
            );
            return;
        };
        // The file writes the entries on one line; the game breaks
        // them, so authors never need `\n`.
        let text = format_audience_answer(&question.lifeline_audience_answer);
        self.show_lifeline_text(&self.widgets().btn_audience, &text);
    }

    fn show_lifeline_text(&self, button: &gtk::Button, text: &str) {
        let widgets = self.widgets();
        widgets
            .lbl_lifeline_answer
            .set_text(&self.currency().swap(text));
        button.set_visible(false);
        widgets.lbl_lifeline_answer.set_visible(true);
    }

    #[doc(hidden)]
    pub fn use_fifty_fifty_lifeline(&self) {
        if !self.begin_lifeline() {
            return;
        }
        crate::stats::update(|stats| stats.lifeline_used(crate::stats::Lifeline::FiftyFifty));

        let state = self.state().borrow();
        let Some(question) = state.current_question_data() else {
            drop(state);
            glib::g_warning!(
                crate::APPLICATION_ID,
                "a lifeline fired without a current question"
            );
            return;
        };
        for hidden in question.lifeline_fifty_fifty_hide {
            self.answer_button(hidden).set_visible(false);
        }

        self.widgets().btn_fifty_fifty.set_visible(false);
    }
}
