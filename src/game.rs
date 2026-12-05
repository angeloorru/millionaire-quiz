//! The game state and flow: questions, answers, verdicts, lifelines and
//! the win screen.

use adw::prelude::*;
use gtk::glib;
use std::time::Duration;

use crate::questions::{answer_index, QUESTIONS};
use crate::window::WhoWantsToBeAMillionaireWindow;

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

/// Mutable game state: the current question and whether the game is
/// locked.
#[derive(Default)]
pub struct GameState {
    pub current_question: usize,
    pub game_locked: bool,
}

impl GameState {
    pub fn current_question(&self) -> usize {
        self.current_question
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
        self.current_question == QUESTIONS.len() - 1
    }

    /// Back to question 1, game unlocked.
    pub fn reset(&mut self) {
        self.current_question = 0;
        self.game_locked = false;
    }
}

impl WhoWantsToBeAMillionaireWindow {
    fn answer_button(&self, letter: char) -> &gtk::Button {
        &self.widgets().answer_buttons[answer_index(letter)]
    }

    /// Run `action` on the window after `ms` milliseconds.
    fn after(&self, ms: u64, action: impl FnOnce(&Self) + 'static) {
        let window = self.downgrade();
        glib::timeout_add_local_once(Duration::from_millis(ms), move || {
            if let Some(window) = window.upgrade() {
                action(&window);
            }
        });
    }

    pub(crate) fn start_game(&self) {
        let widgets = self.widgets();
        self.state().borrow_mut().reset();

        widgets.btn_fifty_fifty.set_visible(true);
        widgets.btn_call.set_visible(true);
        widgets.btn_audience.set_visible(true);

        widgets.lbl_money.set_text("£0");
        self.show_current_question();
    }

    fn show_current_question(&self) {
        let widgets = self.widgets();
        let current = self.state().borrow().current_question();
        let question = &QUESTIONS[current];

        widgets.lbl_question.set_text(question.question);
        for (label, answer) in widgets.answer_labels.iter().zip(question.answers) {
            label.set_text(answer);
        }

        // Highlight the current rung of the money ladder.
        for (index, label) in widgets.lbl_ladder.iter().enumerate() {
            if QUESTIONS.len() - 1 - index == current {
                label.add_css_class("current");
            } else {
                label.remove_css_class("current");
            }
        }
    }

    /// Clear the highlight classes and restore hidden widgets, readying
    /// the board for the next question.
    fn reset_view(&self) {
        let widgets = self.widgets();
        for (index, button) in widgets.answer_buttons.iter().enumerate() {
            button.remove_css_class(CORRECT_CLASSES[index]);
            button.remove_css_class(INCORRECT_CLASSES[index]);
        }
        widgets.lbl_lifeline_answer.set_visible(false);
        for button in &widgets.answer_buttons {
            button.set_visible(true);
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
        drop(state);

        let widgets = self.widgets();
        widgets.answer_buttons[index].add_css_class("btn-answer-pulse");
        widgets.answer_sound.play();

        self.after(1500, move |window| window.reveal_verdict(index));
    }

    #[doc(hidden)]
    pub fn reveal_verdict(&self, index: usize) {
        let widgets = self.widgets();
        let button = &widgets.answer_buttons[index];
        button.remove_css_class("btn-answer-pulse");

        let is_correct =
            QUESTIONS[self.state().borrow().current_question()].correct_index() == index;

        if is_correct {
            button.add_css_class(CORRECT_CLASSES[index]);
            self.after(1000, |window| window.on_correct_answer());
        } else {
            button.add_css_class(INCORRECT_CLASSES[index]);
            self.after(1000, |window| window.on_wrong_answer());
        }
    }

    #[doc(hidden)]
    pub fn on_correct_answer(&self) {
        let widgets = self.widgets();
        let mut state = self.state().borrow_mut();

        widgets
            .lbl_money
            .set_text(QUESTIONS[state.current_question()].money_earned_if_answered);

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

    #[doc(hidden)]
    pub fn on_wrong_answer(&self) {
        let widgets = self.widgets();
        self.state().borrow_mut().reset();

        self.reset_view();
        widgets.lbl_money.set_text("£0");
        self.show_current_question();

        widgets.btn_call.set_visible(true);
        widgets.btn_fifty_fifty.set_visible(true);
        widgets.btn_audience.set_visible(true);
    }

    fn show_win_screen(&self) {
        self.add_css_class("bg-sparks");

        let widgets = self.widgets();
        widgets.lbl_info.add_css_class("highlight");
        widgets
            .lbl_info
            .set_text("Congratulations! You have won £1 million, don't spend it all at once.");
        widgets.lbl_info.set_visible(true);
    }

    #[doc(hidden)]
    pub fn use_call_lifeline(&self) {
        if self.state().borrow().is_locked() {
            return;
        }

        self.widgets().lifeline_sound.play();

        let question = &QUESTIONS[self.state().borrow().current_question()];
        self.show_lifeline_text(&self.widgets().btn_call, question.lifeline_call_answer);
    }

    #[doc(hidden)]
    pub fn use_audience_lifeline(&self) {
        if self.state().borrow().is_locked() {
            return;
        }

        self.widgets().lifeline_sound.play();

        let question = &QUESTIONS[self.state().borrow().current_question()];
        self.show_lifeline_text(
            &self.widgets().btn_audience,
            question.lifeline_audience_answer,
        );
    }

    fn show_lifeline_text(&self, button: &gtk::Button, text: &str) {
        let widgets = self.widgets();
        widgets.lbl_lifeline_answer.set_text(text);
        button.set_visible(false);
        widgets.lbl_lifeline_answer.set_visible(true);
    }

    #[doc(hidden)]
    pub fn use_fifty_fifty_lifeline(&self) {
        if self.state().borrow().is_locked() {
            return;
        }

        self.widgets().lifeline_sound.play();

        let question = &QUESTIONS[self.state().borrow().current_question()];
        for hidden in question.lifeline_fifty_fifty_hide {
            self.answer_button(hidden).set_visible(false);
        }

        self.widgets().btn_fifty_fifty.set_visible(false);
    }
}
