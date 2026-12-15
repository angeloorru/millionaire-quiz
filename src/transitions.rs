//! The question transitions: the entrance, exit and verdict-flair
//! classes and the timers that sequence them.

use adw::prelude::*;

use crate::window::{MillionaireQuizWindow, Phase};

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

impl MillionaireQuizWindow {
    /// Whether the question transitions (entrance, exit, verdict flair)
    /// run: off in the fast test chain (which pins the game flow without
    /// them) and when the desktop asks for no animations.
    /// `gtk-enable-animations` is what the GNOME "Reduce Animation"
    /// toggle turns off. Read at each transition, so changing the setting
    /// applies to the next question.
    pub(crate) fn animations_enabled() -> bool {
        !crate::fast_test()
            && gtk::Settings::default().is_some_and(|settings| settings.is_gtk_enable_animations())
    }

    /// The current question's entrance: the question then the answers
    /// slide and fade in, staggered by the CSS delay on each
    /// btn-answer-a..d. The clock above has already started; the
    /// entrance is short enough not to matter. The variant alternates
    /// per entrance so the animation restarts even when GTK sees no
    /// style change between questions.
    pub(crate) fn play_entrance(&self, current: usize) {
        if !Self::animations_enabled() {
            return;
        }
        let widgets = self.widgets();
        let variant = self.next_enter_variant();
        widgets
            .lbl_question
            .add_css_class(QUESTION_ENTER_CLASSES[variant]);
        // The answers are invisible until their stagger slot comes:
        // the game refuses to lock one while the entrance runs (see
        // `on_answer`), and the pointer cannot hit them either. Only
        // the `can-target` steering flag changes: unlike sensitivity,
        // it carries no theme styling, so the entrance looks exactly
        // the same. The focus stays where `show_current_question`
        // put it, on the first answer.
        for button in &widgets.answer_buttons {
            button.set_can_target(false);
            button.add_css_class(ANSWER_ENTER_CLASSES[variant]);
        }
        self.set_entrance_open(true);
        // The finish runs on its own clock, deliberately outside the
        // verdict-chain slot: the entrance is a view concern, and the
        // verdict chain keeps its single-slot invariant. The weak
        // window and the question index make a stale source a no-op
        // after a restart.
        self.after_untracked(QUESTION_ENTER_MS, move |window| {
            window.finish_entrance(current);
        });
    }

    /// The entrance stagger is over: the answers become answerable and
    /// the pointer reaches them again. A no-op when the board has
    /// moved on (a stale source from an abandoned question) or the
    /// game is no longer playing.
    fn finish_entrance(&self, question: usize) {
        let state = self.state().borrow();
        if state.current_question() != question || state.phase() != Phase::Playing {
            return;
        }
        drop(state);
        let widgets = self.widgets();
        for button in &widgets.answer_buttons {
            button.set_can_target(true);
        }
        self.set_entrance_open(false);
        // The first answer takes focus only when nothing else holds
        // it: the focus normally sits there from the moment the
        // question appeared, so this covers the case where the grab
        // failed while the board was hidden.
        if self.root().and_then(|root| root.focus()).is_none() {
            let _ = widgets.answer_buttons[0].grab_focus();
        }
    }

    /// Clear the question transition classes: entrance, exit and
    /// verdict flair on the question label and the answer buttons.
    /// Cleared before the next phase is applied, so each widget never
    /// wears two animation classes at once.
    pub(crate) fn clear_transition_classes(&self) {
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

    /// The correct verdict's wait is over: slide the answered question
    /// out when animations run and another question follows. Returns
    /// whether the exit started; the caller runs `on_correct_answer`
    /// directly when it did not (the last question wins straight away
    /// and the win screen has its own celebration, and with animations
    /// off there is no exit to wait for). The exit's `after` is
    /// scheduled from inside the fired verdict callback: `after` has
    /// already taken the old source id, so the single pending-timer
    /// slot stays consistent, and a phase change during the exit
    /// cancels it (see `set_phase`).
    pub(crate) fn begin_exit(&self) -> bool {
        let last = self.state().borrow().is_last_question();
        if last || !Self::animations_enabled() {
            return false;
        }
        let widgets = self.widgets();
        self.clear_transition_classes();
        widgets.lbl_question.add_css_class(QUESTION_EXIT_CLASS);
        for button in &widgets.answer_buttons {
            button.add_css_class(ANSWER_EXIT_CLASS);
        }
        self.after(QUESTION_EXIT_MS, MillionaireQuizWindow::on_correct_answer);
        true
    }
}
