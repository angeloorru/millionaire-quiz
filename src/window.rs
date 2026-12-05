// The game window and all gameplay logic.
//
// The layout places every widget at design coordinates that scale with
// the window, styled by the embedded `style.css` GResource (see
// `lib.rs`).

use adw::prelude::*;
use adw::subclass::prelude::*;
use gtk::glib;
use std::cell::{Cell, RefCell};
use std::time::Duration;

use crate::questions::QUESTIONS;
use crate::RESOURCE_BASE;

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

/// The answer letter ('A'..='D') for an answer button index.
pub fn answer_letter(index: usize) -> char {
    (b'A' + index as u8) as char
}

/// Play the sound at `path` under `RESOURCE_BASE`, building a fresh
/// media stream each time: replaying an ended `MediaStream` loses audio
/// (the GStreamer sink does not restart properly after EOS).
fn play_sound(sound: &RefCell<gtk::MediaFile>, path: &str) {
    let mut stream = sound.borrow_mut();
    *stream = gtk::MediaFile::for_resource(&format!("{RESOURCE_BASE}/{path}"));
    stream.play();
}

/// The game's widgets.
pub struct Widgets {
    pub board: gtk::Box,
    /// The provider that injects the font styles scaled to the board.
    font_provider: gtk::CssProvider,
    /// The scale the current styles were generated for.
    font_scale: Cell<f64>,
    pub icon_call: gtk::Image,
    pub icon_audience: gtk::Image,
    pub lbl_money: gtk::Label,
    pub lbl_ladder: [gtk::Label; QUESTIONS.len()],
    pub btn_fifty_fifty: gtk::Button,
    pub btn_call: gtk::Button,
    pub btn_audience: gtk::Button,
    pub lbl_question: gtk::Label,
    pub answer_buttons: [gtk::Button; 4],
    pub answer_labels: [gtk::Label; 4],
    pub lbl_lifeline_answer: gtk::Label,
    pub lbl_info: gtk::Label,
    /// The click sound, rebuilt and replayed on each answer.
    answer_sound: RefCell<gtk::MediaFile>,
    /// The tap sound, rebuilt and replayed on each lifeline use.
    lifeline_sound: RefCell<gtk::MediaFile>,
}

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

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct WhoWantsToBeAMillionaireWindow {
        pub widgets: std::cell::OnceCell<Widgets>,
        pub state: RefCell<GameState>,
        /// The window size the last font update was scheduled for.
        last_size: Cell<(i32, i32)>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for WhoWantsToBeAMillionaireWindow {
        const NAME: &'static str = "WhoWantsToBeAMillionaireWindow";
        type Type = super::WhoWantsToBeAMillionaireWindow;
        type ParentType = adw::ApplicationWindow;
    }

    impl ObjectImpl for WhoWantsToBeAMillionaireWindow {
        fn constructed(&self) {
            self.parent_constructed();
            let obj = self.obj();
            let widgets = Widgets::build(&obj);
            self.widgets.set(widgets).ok();
            obj.start_game();
        }
    }

    impl WidgetImpl for WhoWantsToBeAMillionaireWindow {
        /// The window always measures at the design size. The children
        /// scale with the allocation, so their natural sizes (which
        /// grow with the scaled fonts) must not feed back into the
        /// window's size negotiation — that would make the window
        /// resize itself whenever the fonts are rescaled or the
        /// question changes, zooming forever.
        fn measure(&self, orientation: gtk::Orientation, _for_size: i32) -> (i32, i32, i32, i32) {
            let size = if orientation == gtk::Orientation::Horizontal {
                1298
            } else {
                720
            };
            (size, size, -1, -1)
        }

        fn size_allocate(&self, width: i32, height: i32, baseline: i32) {
            // Refresh the scaled styles for the new window size before
            // the children are allocated, so the text never measures
            // with stale styles (which produced transient warnings and
            // clipping). Internal relayouts keep the window size and
            // must not trigger a new update.
            if self.last_size.replace((width, height)) != (width, height) {
                if let Some(widgets) = self.widgets.get() {
                    widgets.update_font_scale(width);
                }
            }
            self.parent_size_allocate(width, height, baseline);
        }
    }
    impl WindowImpl for WhoWantsToBeAMillionaireWindow {}
    impl ApplicationWindowImpl for WhoWantsToBeAMillionaireWindow {}
    impl AdwApplicationWindowImpl for WhoWantsToBeAMillionaireWindow {}

    /// A child with its design rectangle, placed at design coordinates
    /// scaled to the board's allocation. The flag marks children that
    /// grow vertically to fit their text (the question, the win
    /// message and the lifeline answer).
    pub type PlacedChild = (glib::WeakRef<gtk::Widget>, (f64, f64, f64, f64), bool);

    #[derive(Default)]
    pub struct BoardLayout {
        pub children: RefCell<Vec<PlacedChild>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for BoardLayout {
        const NAME: &'static str = "WwtbamBoardLayout";
        type Type = super::BoardLayout;
        type ParentType = gtk::LayoutManager;
    }

    impl ObjectImpl for BoardLayout {}

    impl LayoutManagerImpl for BoardLayout {
        /// The board always measures at the design size. Its children
        /// are placed by fractions and scale with the allocation, so
        /// their natural sizes (which grow with the scaled fonts) must
        /// not feed back into the window's size negotiation — that
        /// would make the window resize itself whenever the fonts are
        /// rescaled or the question changes, zooming forever.
        fn measure(
            &self,
            _widget: &gtk::Widget,
            orientation: gtk::Orientation,
            _for_size: i32,
        ) -> (i32, i32, i32, i32) {
            let size = if orientation == gtk::Orientation::Horizontal {
                Widgets::DESIGN_WIDTH
            } else {
                Widgets::DESIGN_HEIGHT
            } as i32;
            (size, size, -1, -1)
        }

        fn allocate(&self, _widget: &gtk::Widget, width: i32, height: i32, _baseline: i32) {
            let scale_x = width as f64 / Widgets::DESIGN_WIDTH;
            let scale_y = height as f64 / Widgets::DESIGN_HEIGHT;
            for (child, (x, y, w, h), grow) in self.children.borrow().iter() {
                if let Some(child) = child.upgrade() {
                    let alloc_w = (w * scale_x) as i32;
                    let alloc_h = (h * scale_y) as i32;
                    let (alloc_y, alloc_h) = if *grow {
                        // Grow upward from the design bottom edge so the
                        // text always fits inside the box.
                        let (_, natural_h, _, _) =
                            child.measure(gtk::Orientation::Vertical, alloc_w);
                        let height = natural_h.max(alloc_h);
                        (((y + h) * scale_y) as i32 - height, height)
                    } else {
                        ((y * scale_y) as i32, alloc_h)
                    };
                    let allocation =
                        gtk::Allocation::new((x * scale_x) as i32, alloc_y, alloc_w, alloc_h);
                    child.size_allocate(&allocation, -1);
                }
            }
        }
    }
}

// The board's layout manager: places the children at design
// coordinates scaled to the board, and always measures at the design
// size, so scaled text cannot feed back into the window's size
// negotiation.
glib::wrapper! {
    pub struct BoardLayout(ObjectSubclass<imp::BoardLayout>)
        @extends gtk::LayoutManager;
}

impl Default for BoardLayout {
    fn default() -> Self {
        Self::new()
    }
}

impl BoardLayout {
    pub fn new() -> Self {
        glib::Object::builder().build()
    }

    /// Place `widget` on the board at `(x, y, width, height)` in design
    /// coordinates, scaled proportionally with the board.
    pub fn add(
        &self,
        board: &impl IsA<gtk::Widget>,
        widget: &impl IsA<gtk::Widget>,
        (x, y, width, height): (f64, f64, f64, f64),
    ) {
        self.add_internal(board, widget, (x, y, width, height), false);
    }

    /// Like `add`, but the child grows vertically from its design
    /// bottom edge so long text fits inside the box.
    pub fn add_growing(
        &self,
        board: &impl IsA<gtk::Widget>,
        widget: &impl IsA<gtk::Widget>,
        (x, y, width, height): (f64, f64, f64, f64),
    ) {
        self.add_internal(board, widget, (x, y, width, height), true);
    }

    fn add_internal(
        &self,
        board: &impl IsA<gtk::Widget>,
        widget: &impl IsA<gtk::Widget>,
        rect: (f64, f64, f64, f64),
        grow: bool,
    ) {
        widget.set_parent(board);
        let widget: gtk::Widget = widget.clone().upcast();
        self.imp()
            .children
            .borrow_mut()
            .push((widget.downgrade(), rect, grow));
    }
}

glib::wrapper! {
    pub struct WhoWantsToBeAMillionaireWindow(ObjectSubclass<imp::WhoWantsToBeAMillionaireWindow>)
        @extends adw::ApplicationWindow, gtk::ApplicationWindow, gtk::Window, gtk::Widget,
        @implements gtk::gio::ActionGroup, gtk::gio::ActionMap,
                    gtk::Buildable, gtk::ConstraintTarget,
                    gtk::Native, gtk::Root, gtk::ShortcutManager;
}

impl WhoWantsToBeAMillionaireWindow {
    pub fn new(app: &adw::Application) -> Self {
        glib::Object::builder().property("application", app).build()
    }

    /// The game's widgets, for UI customization and for tests.
    pub fn widgets(&self) -> &Widgets {
        self.imp()
            .widgets
            .get()
            .expect("widgets are built in constructed()")
    }

    /// The mutable game state (number of the current question, lock
    /// state). Used by the integration tests to inspect and set up
    /// game situations.
    #[doc(hidden)]
    pub fn state(&self) -> &RefCell<GameState> {
        &self.imp().state
    }

    /// The current font scale (board width / design width). Used by the
    /// tests to observe the dynamic font sizing.
    #[doc(hidden)]
    pub fn font_scale(&self) -> f64 {
        self.widgets().font_scale.get()
    }

    fn answer_button(&self, letter: char) -> &gtk::Button {
        &self.widgets().answer_buttons[(letter as u8 - b'A') as usize]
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

    fn start_game(&self) {
        let widgets = self.widgets();
        self.imp().state.borrow_mut().reset();

        widgets.btn_fifty_fifty.set_visible(true);
        widgets.btn_call.set_visible(true);
        widgets.btn_audience.set_visible(true);

        widgets.lbl_money.set_text("£0");
        self.show_current_question();
    }

    fn show_current_question(&self) {
        let widgets = self.widgets();
        let current = self.imp().state.borrow().current_question();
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
        let mut state = self.imp().state.borrow_mut();
        if state.is_locked() {
            return;
        }
        state.lock();
        drop(state);

        let widgets = self.widgets();
        widgets.answer_buttons[index].add_css_class("btn-answer-pulse");
        play_sound(&widgets.answer_sound, "sounds/click-a.ogg");

        self.after(1500, move |window| window.reveal_verdict(index));
    }

    #[doc(hidden)]
    pub fn reveal_verdict(&self, index: usize) {
        let widgets = self.widgets();
        let button = &widgets.answer_buttons[index];
        button.remove_css_class("btn-answer-pulse");

        let is_correct = QUESTIONS[self.imp().state.borrow().current_question()].correct_answer
            == answer_letter(index);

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
        let mut state = self.imp().state.borrow_mut();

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
        self.imp().state.borrow_mut().reset();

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
        if self.imp().state.borrow().is_locked() {
            return;
        }

        play_sound(&self.widgets().lifeline_sound, "sounds/tap-b.ogg");

        let question = &QUESTIONS[self.imp().state.borrow().current_question()];
        self.show_lifeline_text(&self.widgets().btn_call, question.lifeline_call_answer);
    }

    #[doc(hidden)]
    pub fn use_audience_lifeline(&self) {
        if self.imp().state.borrow().is_locked() {
            return;
        }

        play_sound(&self.widgets().lifeline_sound, "sounds/tap-b.ogg");

        let question = &QUESTIONS[self.imp().state.borrow().current_question()];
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
        if self.imp().state.borrow().is_locked() {
            return;
        }

        play_sound(&self.widgets().lifeline_sound, "sounds/tap-b.ogg");

        let question = &QUESTIONS[self.imp().state.borrow().current_question()];
        for hidden in question.lifeline_fifty_fifty_hide {
            self.answer_button(hidden).set_visible(false);
        }

        self.widgets().btn_fifty_fifty.set_visible(false);
    }
}

impl Widgets {
    /// The design size of the game area: the 1298x720 window minus the
    /// Adwaita header bar, which is 47px tall.
    /// All coordinates below use this coordinate space and are converted
    /// to fractions, so the board scales with the window.
    /// Public (doc-hidden) for the tests.
    #[doc(hidden)]
    pub const DESIGN_WIDTH: f64 = 1298.0;

    /// The current answer click stream. A fresh one is built on each
    /// play; the tests use the identity to pin that behaviour.
    /// Public (doc-hidden) for the tests.
    #[doc(hidden)]
    pub fn answer_sound(&self) -> gtk::MediaFile {
        self.answer_sound.borrow().clone()
    }

    /// The current lifeline tap stream. A fresh one is built on each
    /// play; the tests use the identity to pin that behaviour.
    /// Public (doc-hidden) for the tests.
    #[doc(hidden)]
    pub fn lifeline_sound(&self) -> gtk::MediaFile {
        self.lifeline_sound.borrow().clone()
    }
    const DESIGN_HEIGHT: f64 = 673.0;

    /// Place `widget` on the board at `(x, y, width, height)` in design
    /// coordinates, scaled proportionally with the window.
    fn place(
        board: &gtk::Box,
        layout: &BoardLayout,
        widget: &impl IsA<gtk::Widget>,
        (x, y, width, height): (f64, f64, f64, f64),
    ) {
        layout.add(board, widget, (x, y, width, height));
    }

    /// Like `place`, but the widget grows vertically from its design
    /// bottom edge so its text always fits.
    fn place_growing(
        board: &gtk::Box,
        layout: &BoardLayout,
        widget: &impl IsA<gtk::Widget>,
        (x, y, width, height): (f64, f64, f64, f64),
    ) {
        layout.add_growing(board, widget, (x, y, width, height));
    }

    /// Reload the scaled styles for the given window width (the board
    /// fills the window, so the scale is its width / design width).
    fn update_font_scale(&self, window_width: i32) {
        let new_scale = window_width as f64 / Self::DESIGN_WIDTH;
        if (new_scale - self.font_scale.get()).abs() < 0.001 {
            return;
        }
        self.font_scale.set(new_scale);
        self.font_provider
            .load_from_data(&Self::scaled_fonts_css(new_scale));
        let icon_size = (34.0 * new_scale).round() as i32;
        self.icon_call.set_pixel_size(icon_size);
        self.icon_audience.set_pixel_size(icon_size);
    }

    /// The CSS that renders the design font sizes, paddings and badge
    /// geometry (in px) at `scale` × the design size.
    fn scaled_fonts_css(scale: f64) -> String {
        let px = |design: f64| (design * scale).round();
        format!(
            ".lbl-money {{ font-size: {}px; }}\n\
             .question {{ font-size: {}px; padding: {}px {}px; }}\n\
             .ladder {{ padding: {}px {}px; }}\n\
             .ladder-level {{ font-size: {}px; min-height: {}px; }}\n\
             .ladder-level.current {{ font-size: {}px; }}\n\
             .lbl-info {{ font-size: {}px; padding: {}px {}px; }}\n\
             .lbl-lifeline-answer {{ font-size: {}px; padding: 0 {}px; }}\n\
             .lbl-lifeline-50-50 {{ font-size: {}px; }}\n\
             .btn-answer label {{ font-size: {}px; }}\n\
             .btn-answer .answer-letter {{ font-size: {}px; min-width: {}px; \
             min-height: {}px; margin: {}px 0 {}px {}px; }}\n",
            px(40.0),
            px(24.0),
            px(8.0),
            px(24.0),
            px(6.0),
            px(14.0),
            px(18.0),
            px(42.0),
            px(22.0),
            px(30.0),
            px(12.0),
            px(24.0),
            px(20.0),
            px(16.0),
            px(17.0),
            px(20.0),
            px(20.0),
            px(44.0),
            px(44.0),
            px(7.0),
            px(7.0),
            px(12.0),
        )
    }

    /// Build the widget tree in code, at design coordinates scaled with
    /// the window.
    fn build(window: &WhoWantsToBeAMillionaireWindow) -> Widgets {
        // The tests build windows directly, without calling `activate`,
        // so register the compiled-in resources here too.
        crate::ensure_resources_registered();

        window.set_title(Some("Who Wants to Be a Millionaire?"));
        window.set_default_size(1298, 720);
        window.set_icon_name(Some("whoWantsToBeAMillionaire"));

        // AdwApplicationWindow does not support GtkWindow titlebars, so the
        // header bar is a plain child of a vertical box that holds the game
        // layout.
        let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
        content.append(&gtk::HeaderBar::new());

        // The board is a widget the layout manager arranges the
        // children on. It expands to fill the window at any size; the
        // layout scales the children with it.
        let board = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        board.add_css_class("board");
        board.set_hexpand(true);
        board.set_vexpand(true);
        let layout = BoardLayout::new();
        board.set_layout_manager(Some(layout.clone().upcast::<gtk::LayoutManager>()));

        let lbl_money = gtk::Label::new(Some("£0"));
        lbl_money.set_xalign(1.0);
        lbl_money.add_css_class("lbl-money");
        Self::place(&board, &layout, &lbl_money, (1020.0, 45.0, 210.0, 48.0));

        // The money ladder: the prize for each question, highest at the
        // top. The current question's rung is highlighted in
        // `show_current_question`.
        let ladder = gtk::Box::new(gtk::Orientation::Vertical, 0);
        ladder.add_css_class("ladder");
        let lbl_ladder: [gtk::Label; QUESTIONS.len()] = std::array::from_fn(|index| {
            let index = QUESTIONS.len() - 1 - index;
            let label = gtk::Label::new(Some(QUESTIONS[index].money_earned_if_answered));
            label.add_css_class("ladder-level");
            ladder.append(&label);
            label
        });
        Self::place(&board, &layout, &ladder, (1080.0, 120.0, 190.0, 440.0));

        let lbl_lifeline_answer = gtk::Label::new(None);
        lbl_lifeline_answer.set_justify(gtk::Justification::Center);
        lbl_lifeline_answer.set_wrap(true);
        lbl_lifeline_answer.add_css_class("lbl-lifeline-answer");
        lbl_lifeline_answer.set_visible(false);
        Self::place_growing(
            &board,
            &layout,
            &lbl_lifeline_answer,
            (368.0, 240.0, 337.0, 64.0),
        );

        let lbl_info = gtk::Label::new(None);
        lbl_info.set_justify(gtk::Justification::Center);
        lbl_info.set_wrap(true);
        lbl_info.add_css_class("lbl-info");
        lbl_info.set_visible(false);
        Self::place_growing(&board, &layout, &lbl_info, (87.0, 320.0, 900.0, 64.0));

        let btn_fifty_fifty = Self::lifeline_button("btn-lifeline-fifty-fifty");
        let lbl_fifty_fifty = gtk::Label::new(Some("50:50"));
        lbl_fifty_fifty.add_css_class("lbl-lifeline-50-50");
        btn_fifty_fifty.set_child(Some(&lbl_fifty_fifty));
        Self::place(&board, &layout, &btn_fifty_fifty, (80.0, 40.0, 61.0, 61.0));
        let icon_call = Self::lifeline_icon("icon-phone.png");
        let icon_audience = Self::lifeline_icon("icon-audience.png");
        let btn_call = Self::lifeline_button("btn-lifeline-call");
        btn_call.set_child(Some(&icon_call));
        Self::place(&board, &layout, &btn_call, (200.0, 40.0, 61.0, 61.0));
        let btn_audience = Self::lifeline_button("btn-lifeline-audience");
        btn_audience.set_child(Some(&icon_audience));
        Self::place(&board, &layout, &btn_audience, (320.0, 40.0, 61.0, 61.0));

        let lbl_question = gtk::Label::new(None);
        lbl_question.set_justify(gtk::Justification::Center);
        lbl_question.set_wrap(true);
        lbl_question.add_css_class("question");
        Self::place_growing(&board, &layout, &lbl_question, (147.0, 414.0, 780.0, 90.0));

        let (answer_buttons, answer_labels) = Self::build_answer_buttons(&board, &layout);

        // The game sounds live here, rebuilt with a fresh stream on
        // each play (see `play_sound`).
        let answer_sound = RefCell::new(gtk::MediaFile::new());
        let lifeline_sound = RefCell::new(gtk::MediaFile::new());

        content.append(&board);
        window.set_content(Some(&content));

        // Text sizes are design coordinates too: scale them with the
        // board. The scaled styles are injected by a dedicated provider,
        // refreshed on window resizes.
        let font_provider = gtk::CssProvider::new();
        if let Some(display) = gtk::gdk::Display::default() {
            gtk::style_context_add_provider_for_display(
                &display,
                &font_provider,
                gtk::STYLE_PROVIDER_PRIORITY_USER,
            );
        }
        // Design scale 1 until the board is allocated.
        font_provider.load_from_data(&Self::scaled_fonts_css(1.0));

        let widgets = Widgets {
            board,
            font_provider,
            font_scale: Cell::new(1.0),
            icon_call,
            icon_audience,
            lbl_money,
            lbl_ladder,
            btn_fifty_fifty,
            btn_call,
            btn_audience,
            lbl_question,
            answer_buttons,
            answer_labels,
            lbl_lifeline_answer,
            lbl_info,
            answer_sound,
            lifeline_sound,
        };

        widgets.connect_signals(window);

        widgets
    }

    fn build_answer_buttons(
        board: &gtk::Box,
        layout: &BoardLayout,
    ) -> ([gtk::Button; 4], [gtk::Label; 4]) {
        const CLASSES: [&str; 4] = [
            "btn-answer-a",
            "btn-answer-b",
            "btn-answer-c",
            "btn-answer-d",
        ];
        const RECTS: [(f64, f64, f64, f64); 4] = [
            (42.0, 520.0, 480.0, 60.0),
            (552.0, 520.0, 480.0, 60.0),
            (42.0, 592.0, 480.0, 60.0),
            (552.0, 592.0, 480.0, 60.0),
        ];

        let labels: [gtk::Label; 4] = std::array::from_fn(|_| {
            let label = gtk::Label::new(None);
            label.set_halign(gtk::Align::Start);
            label
        });
        let buttons: [gtk::Button; 4] = std::array::from_fn(|index| {
            // The button shows the answer letter followed by the
            // answer text.
            let letter = gtk::Label::new(Some(&format!("{}:", answer_letter(index))));
            letter.add_css_class("answer-letter");
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            row.set_halign(gtk::Align::Start);
            row.append(&letter);
            row.append(&labels[index]);

            let button = gtk::Button::new();
            button.set_can_focus(false);
            button.set_child(Some(&row));
            button.add_css_class("btn-answer");
            button.add_css_class(CLASSES[index]);
            Self::place(board, layout, &button, RECTS[index]);
            button
        });

        (buttons, labels)
    }

    fn lifeline_button(class: &str) -> gtk::Button {
        let button = gtk::Button::new();
        button.set_can_focus(false);
        button.add_css_class("btn-lifeline");
        button.add_css_class(class);
        button
    }

    fn lifeline_icon(file: &str) -> gtk::Image {
        let image = gtk::Image::from_resource(&format!("{RESOURCE_BASE}/img/{file}"));
        image.set_pixel_size(34);
        image
    }

    fn connect_signals(&self, window: &WhoWantsToBeAMillionaireWindow) {
        for (index, button) in self.answer_buttons.iter().enumerate() {
            let window = window.downgrade();
            button.connect_clicked(move |_| {
                if let Some(window) = window.upgrade() {
                    window.on_answer(index);
                }
            });
        }

        let window_call = window.downgrade();
        self.btn_call.connect_clicked(move |_| {
            if let Some(window) = window_call.upgrade() {
                window.use_call_lifeline();
            }
        });

        let window_audience = window.downgrade();
        self.btn_audience.connect_clicked(move |_| {
            if let Some(window) = window_audience.upgrade() {
                window.use_audience_lifeline();
            }
        });

        let window_fifty_fifty = window.downgrade();
        self.btn_fifty_fifty.connect_clicked(move |_| {
            if let Some(window) = window_fifty_fifty.upgrade() {
                window.use_fifty_fifty_lifeline();
            }
        });
    }
}
