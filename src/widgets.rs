//! The game's widgets: the UI tree, built in code at design
//! coordinates that scale with the window.

use adw::prelude::*;
use std::cell::{Cell, RefCell};
use std::time::Duration;

use crate::RESOURCE_BASE;
use crate::board_layout::{BoardLayout, DesignRects, Rect};
use crate::questions::{Question, answer_letter};
use crate::settings::Currency;
use crate::sound::Sound;
use crate::timer::Timer;
use crate::window::{MillionaireQuizWindow, Phase};

/// An end screen: the message label over a Play Again / Quit row, on
/// a navy panel over a dimmed backdrop. The won, lost and walked-away
/// screens share the shape, so they share the struct.
pub struct EndScreen {
    /// The stack page: the panel over the dimmed backdrop.
    pub page: gtk::Box,
    /// The message label (the prize text is set by the game flow).
    pub message: gtk::Label,
    pub play_again: gtk::Button,
    pub quit: gtk::Button,
}

/// The pieces of the welcome page `Widgets::build` keeps.
struct WelcomePage {
    page: gtk::Box,
    btn_start: gtk::Button,
    panel: gtk::Box,
    logo: gtk::Image,
    rules: gtk::Label,
    details: gtk::Label,
    feedback: gtk::Label,
    btn_questions_file: gtk::Button,
    currency_buttons: [gtk::Button; 3],
}

/// The game's widgets.
pub struct Widgets {
    /// The screen stack: welcome, game, won and lost pages.
    pub stack: gtk::Stack,
    pub board: gtk::Box,
    /// The header bar above the stack: its measured height tells the
    /// style scaling how tall the board really is.
    header: gtk::HeaderBar,
    /// The board's layout manager: `update_font_scale` asks it for
    /// the sticky orientation decision, so the styles always agree
    /// with the geometry.
    layout: BoardLayout,
    /// The provider that injects the font styles scaled to the board.
    font_provider: gtk::CssProvider,
    /// The scale the current styles were generated for.
    font_scale: Cell<f64>,
    pub icon_call: gtk::Image,
    pub icon_audience: gtk::Image,
    pub icon_walk_away: gtk::Image,
    pub lbl_money: gtk::Label,
    /// The money ladder box the prize labels hang from.
    ladder: gtk::Box,
    pub lbl_ladder: RefCell<Vec<gtk::Label>>,
    pub btn_fifty_fifty: gtk::Button,
    pub btn_call: gtk::Button,
    pub btn_audience: gtk::Button,
    pub lbl_question: gtk::Label,
    pub answer_buttons: [gtk::Button; 4],
    pub answer_labels: [gtk::Label; 4],
    /// The answer letter badges, restyled when the layout flips.
    letter_labels: [gtk::Label; 4],
    /// Whether the current styles were generated for the portrait
    /// layout (the board taller than wide).
    portrait: Cell<bool>,
    pub lbl_lifeline_answer: gtk::Label,
    pub btn_start: gtk::Button,
    pub btn_walk_away: gtk::Button,
    /// The welcome screen's panel: its spacing, paddings and logo
    /// scale with the window like the board, so it always fits.
    pub welcome_panel: gtk::Box,
    pub welcome_logo: gtk::Image,
    /// The welcome page's rules text, refreshed when the currency
    /// changes.
    pub welcome_rules: gtk::Label,
    /// The extra notes shown only when the rules page is opened from
    /// the burger menu's How to Play entry: how the currency choice
    /// and the questions file fall back. Hidden on the start page.
    pub welcome_details: gtk::Label,
    /// The import result shown on the start screen: a success line or
    /// the first validation errors. Shares the notes' slot - only one
    /// of the two shows at a time.
    pub welcome_feedback: gtk::Label,
    /// The start screen's "Questions file…" button, next to the
    /// currency selector.
    pub btn_questions_file: gtk::Button,
    /// The welcome page's currency selector (£ / € / $), in
    /// `Currency::ALL` order.
    pub currency_buttons: [gtk::Button; 3],
    /// The answer clock: the ring with the seconds left, shown while
    /// a question is timed.
    pub timer: Timer,
    pub won: EndScreen,
    pub lost: EndScreen,
    pub walked_away: EndScreen,
    /// The click sound, rebuilt and replayed on each answer.
    pub(crate) answer_sound: Sound,
    /// The tap sound, rebuilt and replayed on each lifeline use.
    pub(crate) lifeline_sound: Sound,
    /// The UI click sound: the same click as the answers, played when
    /// the welcome and end screen buttons are pressed. A separate
    /// instance, so a button click never cuts an answer click short.
    pub(crate) click_sound: Sound,
    /// The looping background music, restarted on every new game.
    pub(crate) music: Sound,
}

/// How an import result is styled on the welcome screen. Public
/// (doc-hidden) for the tests and the import path in `window.rs`.
#[doc(hidden)]
pub enum FeedbackKind {
    /// Green: the import succeeded.
    Success,
    /// Red: the import failed and nothing changed.
    Error,
    /// Amber: the import succeeded, but this system has no fonts for
    /// some of the file's scripts.
    Warning,
}

impl Widgets {
    /// The design size of the game area: 1298x673 design pixels, the
    /// shape the default window opens at (plus the header bar's height
    /// on top). All coordinates below use this coordinate space and
    /// are converted to fractions, so the board scales with the
    /// window. Public (doc-hidden) for the tests.
    #[doc(hidden)]
    pub const DESIGN_WIDTH: f64 = 1298.0;

    /// The design height of the game area, public (doc-hidden) for the
    /// tests.
    #[doc(hidden)]
    pub const DESIGN_HEIGHT: f64 = 673.0;

    /// The design height of the portrait board: the layout used when
    /// the board is taller than wide, the shape a window manager snap
    /// to half a monitor leaves behind. The width matches the
    /// landscape design, so the generated font sizes work for both.
    /// Public (doc-hidden) for the tests.
    #[doc(hidden)]
    pub const PORTRAIT_DESIGN_HEIGHT: f64 = 1442.0;

    /// The scale the current styles were generated for. Public
    /// (doc-hidden) for the tests.
    #[doc(hidden)]
    pub fn font_scale(&self) -> f64 {
        self.font_scale.get()
    }

    /// Whether the board is on the portrait design: the layout's
    /// sticky decision, not the raw shape. Public (doc-hidden) for
    /// the tests.
    #[doc(hidden)]
    pub fn portrait_mode(&self) -> bool {
        self.portrait.get()
    }

    /// The money ladder box (the prize labels hang from it). Public
    /// (doc-hidden) for the tests.
    #[doc(hidden)]
    pub fn ladder_box(&self) -> &gtk::Box {
        &self.ladder
    }

    /// The current answer click stream. A fresh one is built on each
    /// play; the tests use the identity to pin that behaviour.
    /// Public (doc-hidden) for the tests.
    #[doc(hidden)]
    pub fn answer_sound(&self) -> gtk::MediaFile {
        self.answer_sound.stream()
    }

    /// The current lifeline tap stream. A fresh one is built on each
    /// play; the tests use the identity to pin that behaviour.
    /// Public (doc-hidden) for the tests.
    #[doc(hidden)]
    pub fn lifeline_sound(&self) -> gtk::MediaFile {
        self.lifeline_sound.stream()
    }

    /// The current UI click stream. A fresh one is built on each play;
    /// the tests use the identity to pin that behaviour. Public
    /// (doc-hidden) for the tests.
    #[doc(hidden)]
    pub fn click_sound(&self) -> gtk::MediaFile {
        self.click_sound.stream()
    }

    /// The current music stream. A fresh one is built on each play; the
    /// tests use the identity to pin that behaviour.
    /// Public (doc-hidden) for the tests.
    #[doc(hidden)]
    pub fn music(&self) -> gtk::MediaFile {
        self.music.stream()
    }

    /// Whether the music is muted by the window menu toggle. Public
    /// (doc-hidden) for the tests: the test run is silent, so a
    /// volume check could not tell muted and unmuted apart.
    #[doc(hidden)]
    pub fn music_muted(&self) -> bool {
        self.music.is_muted()
    }

    /// The configured music volume. Public (doc-hidden) for the tests:
    /// in a silent run the stream carries no properties (no pipeline
    /// is built), so the configuration is read from the `Sound`.
    #[doc(hidden)]
    pub fn music_volume(&self) -> f64 {
        self.music.volume()
    }

    /// Whether the music is configured to loop. Public (doc-hidden)
    /// for the tests, like `music_volume`.
    #[doc(hidden)]
    pub fn music_looping(&self) -> bool {
        self.music.looping()
    }

    /// Whether the effects are muted by the window menu toggle: the
    /// answer click, the lifeline tap and the button clicks. Public
    /// (doc-hidden) for the tests, like `music_muted`.
    #[doc(hidden)]
    pub fn effects_muted(&self) -> bool {
        self.answer_sound.is_muted()
            && self.lifeline_sound.is_muted()
            && self.click_sound.is_muted()
    }

    /// Rebuild the money ladder for a new game's questions: the prizes
    /// highest first, shown in `currency`.
    pub(crate) fn set_ladder(&self, game_questions: &[Question], currency: Currency) {
        while let Some(child) = self.ladder.first_child() {
            self.ladder.remove(&child);
        }
        let labels = game_questions
            .iter()
            .rev()
            .map(|question| {
                let label =
                    gtk::Label::new(Some(&currency.swap(&question.money_earned_if_answered)));
                label.add_css_class("ladder-level");
                self.ladder.append(&label);
                label
            })
            .collect();
        *self.lbl_ladder.borrow_mut() = labels;
    }

    /// Apply `currency` to the texts the game flow does not set itself:
    /// the welcome rules, the counter's initial prize, the walked-away
    /// screen's initial message and the selector highlight. The ladder,
    /// questions and end messages are swapped by `game.rs` as they are
    /// set.
    pub(crate) fn set_currency(&self, currency: Currency) {
        self.welcome_rules
            .set_text(&currency.swap(Self::RULES_TEXT));
        self.lbl_money.set_text(&currency.swap("£0"));
        self.walked_away
            .message
            .set_text(&currency.swap(Self::WALKED_AWAY_TEXT));
        for (button, candidate) in self.currency_buttons.iter().zip(Currency::ALL) {
            if candidate == currency {
                button.add_css_class("current");
            } else {
                button.remove_css_class("current");
            }
        }
    }

    /// The welcome screen's controls (the currency selector and the
    /// questions-file import) are insensitive while a game runs,
    /// including the suspended How to Play view, so the board cannot
    /// be left in a different currency - or question set - from the
    /// selector.
    pub(crate) fn set_welcome_sensitive(&self, sensitive: bool) {
        for button in &self.currency_buttons {
            button.set_sensitive(sensitive);
        }
        self.btn_questions_file.set_sensitive(sensitive);
    }

    /// Show or hide the How to Play notes. The logo steps aside for
    /// them: the panel is sized so the start page fills the board, and
    /// the notes need the logo's row to fit (see
    /// `welcome_panel_fits_the_window_at_any_size`). Public (doc-hidden)
    /// for the tests.
    #[doc(hidden)]
    pub fn set_details_visible(&self, visible: bool) {
        self.welcome_details.set_visible(visible);
        if visible {
            // The notes and an import result share one slot.
            self.welcome_feedback.set_visible(false);
        }
        self.welcome_logo
            .set_visible(!visible && !self.welcome_feedback.get_visible());
    }

    /// Show an import result in the notes slot: the notes and the logo
    /// step aside so the panel keeps fitting; only one extra block
    /// shows at a time. Public (doc-hidden) for the tests.
    #[doc(hidden)]
    pub fn show_feedback(&self, text: &str, kind: FeedbackKind) {
        self.welcome_details.set_visible(false);
        self.welcome_logo.set_visible(false);
        self.welcome_feedback.set_text(text);
        for class in ["success", "error", "warning"] {
            self.welcome_feedback.remove_css_class(class);
        }
        self.welcome_feedback.add_css_class(match kind {
            FeedbackKind::Success => "success",
            FeedbackKind::Error => "error",
            FeedbackKind::Warning => "warning",
        });
        self.welcome_feedback.set_visible(true);
    }

    /// Hide the import result and bring the logo back unless the notes
    /// are showing. Public (doc-hidden) for the tests.
    #[doc(hidden)]
    pub fn clear_feedback(&self) {
        self.welcome_feedback.set_visible(false);
        if !self.welcome_details.get_visible() {
            self.welcome_logo.set_visible(true);
        }
    }

    /// Place `widget` on the board with its design rectangle in each
    /// layout: the landscape coordinates and the portrait coordinates
    /// used when the board is taller than wide. Both scale with the
    /// board.
    fn place(
        board: &gtk::Box,
        layout: &BoardLayout,
        widget: &impl IsA<gtk::Widget>,
        landscape: Rect,
        portrait: Rect,
    ) {
        layout.add(board, widget, (landscape, portrait));
    }

    /// Like `place`, but the widget keeps the design bottom when the
    /// board is taller than the design.
    fn place_bottom(
        board: &gtk::Box,
        layout: &BoardLayout,
        widget: &impl IsA<gtk::Widget>,
        landscape: Rect,
        portrait: Rect,
    ) {
        layout.add_bottom(board, widget, (landscape, portrait));
    }

    /// Like `place`, but the widget is the question: it grows
    /// vertically from its design bottom edge so its text always
    /// fits, and its top edge anchors the lifeline answer.
    fn place_question(
        board: &gtk::Box,
        layout: &BoardLayout,
        widget: &impl IsA<gtk::Widget>,
        landscape: Rect,
        portrait: Rect,
    ) {
        layout.add_question(board, widget, (landscape, portrait));
    }

    /// Like `place`, but the widget anchors `gap` design px above the
    /// question's top edge, so a growing question pushes it up
    /// instead of covering it.
    fn place_above_question(
        board: &gtk::Box,
        layout: &BoardLayout,
        widget: &impl IsA<gtk::Widget>,
        landscape: Rect,
        portrait: Rect,
        gap: f64,
    ) {
        layout.add_above_question(board, widget, (landscape, portrait), gap);
    }

    /// Like `place`, but the widget grows over the extra vertical
    /// space when the board is taller than the design.
    fn place_stretch(
        board: &gtk::Box,
        layout: &BoardLayout,
        widget: &impl IsA<gtk::Widget>,
        landscape: Rect,
        portrait: Rect,
    ) {
        layout.add_stretch(board, widget, (landscape, portrait));
    }

    /// The board uses the portrait layout when it is taller than
    /// wide: a window manager snap to half a monitor leaves exactly
    /// such a shape. Public (doc-hidden) for the tests.
    #[doc(hidden)]
    pub fn is_portrait(width: f64, height: f64) -> bool {
        width < height
    }

    /// The design height for the active layout.
    pub(crate) fn design_height(portrait: bool) -> f64 {
        if portrait {
            Self::PORTRAIT_DESIGN_HEIGHT
        } else {
            Self::DESIGN_HEIGHT
        }
    }

    /// The scale that maps the active design board onto a board of
    /// `width` x `height` without distorting it: the smaller of the
    /// two axis scales. `BoardLayout::allocate` uses the same formula
    /// and centers the content, so the styles and the geometry always
    /// agree, whatever the window's aspect ratio. Public (doc-hidden)
    /// for the tests.
    #[doc(hidden)]
    pub fn uniform_scale(width: f64, height: f64, portrait: bool) -> f64 {
        (width / Self::DESIGN_WIDTH).min(height / Self::design_height(portrait))
    }

    /// Reload the scaled styles for the given window size. The scale
    /// is uniform over both axes (see `uniform_scale`), so fonts,
    /// badges and shapes keep their proportions - and it switches to
    /// the portrait design when the board is taller than wide.
    pub(crate) fn update_font_scale(&self, window_width: i32, window_height: i32) {
        let board_w = window_width as f64;
        // The board height follows the header bar's real height, not
        // a fixed assumption: a theme with a taller header bar
        // shrinks the board, and the styles must know. Measuring
        // works before the first allocation, so the very first
        // size_allocate already gets the right scale.
        let header_h = self.header.measure(gtk::Orientation::Vertical, -1).1;
        let board_h = (window_height - header_h).max(0) as f64;
        // The layout's sticky decision: the styles follow the same
        // orientation the board allocates with, hysteresis included.
        let portrait = self.layout.decide(board_w, board_h);
        let new_scale = Self::uniform_scale(board_w, board_h, portrait);
        let mode_changed = portrait != self.portrait.get();
        if (new_scale - self.font_scale.get()).abs() < 0.001 && !mode_changed {
            return;
        }
        self.font_scale.set(new_scale);
        self.portrait.set(portrait);
        self.apply_letter_style(portrait);
        self.font_provider
            .load_from_data(&Self::scaled_fonts_css(new_scale, portrait));
        let icon_size = (34.0 * new_scale).round() as i32;
        self.icon_call.set_pixel_size(icon_size);
        self.icon_audience.set_pixel_size(icon_size);
        let walk_icon_size = (18.0 * new_scale).round() as i32;
        self.icon_walk_away.set_pixel_size(walk_icon_size);
        // The welcome screen scales with the board too: the logo and
        // the panel spacing follow the uniform scale, and the scaled
        // styles carry the panel paddings and button sizing. The
        // panel was sized to fit the design board at scale 1, so it
        // fits at any window size.
        let logo_size = (120.0 * new_scale).round() as i32;
        self.welcome_logo.set_pixel_size(logo_size);
        self.welcome_panel
            .set_spacing((18.0 * new_scale).round() as i32);
    }

    /// The answer letter badges for the active layout. Landscape shows
    /// the bare letter with the label stretched like before. Portrait
    /// uses an explicitly square badge - the size request pins the
    /// letter box to 44x44 design pixels, so the hexagon cannot
    /// stretch whatever the button height.
    fn apply_letter_style(&self, portrait: bool) {
        // Unset in landscape (-1): the original sizing applies.
        let badge = if portrait {
            (44.0 * self.font_scale.get()).round() as i32
        } else {
            -1
        };
        for letter in self.letter_labels.iter() {
            letter.set_valign(if portrait {
                gtk::Align::Center
            } else {
                gtk::Align::Fill
            });
            letter.set_size_request(badge, badge);
        }
        // The counter: centered over the ladder in landscape, left
        // aligned with the ladder's left edge in portrait so the text
        // grows into the empty space above the ladder, never toward
        // the screen edge.
        self.lbl_money.set_xalign(if portrait { 0.0 } else { 0.5 });
    }

    /// The CSS that renders the design font sizes, paddings and badge
    /// geometry (in px) at `scale` × the design size. `portrait`
    /// selects the answer button radius for the portrait buttons,
    /// which are taller than the landscape ones: the radius is half
    /// the button height, so the pill ends keep their shape whatever
    /// the button size.
    fn scaled_fonts_css(scale: f64, portrait: bool) -> String {
        let px = |design: f64| (design * scale).round();
        // The portrait buttons are taller than the landscape ones, so
        // their pill ends need a scaled radius; the landscape buttons
        // keep the static 30px radius from the stylesheet.
        let answer_radius = if portrait {
            format!(".btn-answer {{ border-radius: {r}px; }}\n", r = px(45.0))
        } else {
            String::new()
        };
        format!(
            ".lbl-money {{ font-size: {money}px; }}\n\
             .question {{ font-size: {question}px; padding: {question_padding_y}px {question_padding_x}px; }}\n\
             .ladder {{ padding: {ladder_padding_y}px {ladder_padding_x}px; }}\n\
             .ladder-level {{ font-size: {ladder_level}px; min-height: {ladder_min_height}px; }}\n\
             .ladder-level.current {{ font-size: {ladder_level_current}px; }}\n\
             .lbl-lifeline-answer {{ font-size: {lifeline_answer}px; padding: {lifeline_answer_padding_y}px {lifeline_answer_padding_x}px; }}\n\
             .lbl-lifeline-50-50 {{ font-size: {lifeline_50_50}px; }}\n\
             .btn-lifeline-call, .btn-lifeline-audience {{ padding: {lifeline_icon_padding}px; }}\n\
             {answer_radius}\
             .btn-answer label {{ font-size: {answer_label}px; }}\n\
             .btn-answer .answer-letter {{ font-size: {answer_letter}px; min-width: {letter_min_width}px; \
             min-height: {letter_min_height}px; margin: {letter_margin_top}px 0 {letter_margin_bottom}px {letter_margin_left}px; }}\n\
             .welcome-title {{ font-size: {welcome_title}px; }}\n\
             .welcome-rules {{ font-size: {welcome_rules}px; }}\n\
             .welcome-details {{ font-size: {welcome_details}px; }}\n\
             .welcome-feedback {{ font-size: {welcome_feedback}px; }}\n\
             .end-message {{ font-size: {end_message}px; }}\n\
             .btn-gold label {{ font-size: {btn_gold}px; }}\n\
             .screen-panel {{ padding: {panel_padding_y}px {panel_padding_x}px; }}\n\
             .btn-gold {{ padding: {btn_gold_padding_y}px {btn_gold_padding_x}px; \
             min-height: {btn_gold_min_height}px; }}\n\
             .currency-btn {{ font-size: {currency_btn}px; min-height: {currency_btn_min_height}px; \
             padding: {currency_btn_padding_y}px {currency_btn_padding_x}px; }}\n\
             .timer-label {{ font-size: {timer_label}px; }}\n",
            // The portrait counter is left-aligned with the ladder,
            // so its text grows to the right; the smaller font keeps
            // even the biggest prize (£1,000,000) well inside the
            // window, clear of the right edge.
            money = px(if portrait { 24.0 } else { 36.0 }),
            question = px(24.0),
            question_padding_y = px(8.0),
            question_padding_x = px(24.0),
            ladder_padding_y = px(6.0),
            ladder_padding_x = px(14.0),
            ladder_level = px(16.0),
            ladder_min_height = px(30.0),
            ladder_level_current = px(19.0),
            lifeline_answer = px(20.0),
            lifeline_answer_padding_y = px(14.0),
            lifeline_answer_padding_x = px(24.0),
            lifeline_50_50 = px(17.0),
            lifeline_icon_padding = px(12.0),
            answer_label = px(20.0),
            answer_letter = px(20.0),
            letter_min_width = px(44.0),
            letter_min_height = px(44.0),
            letter_margin_top = px(7.0),
            letter_margin_bottom = px(7.0),
            letter_margin_left = px(12.0),
            welcome_title = px(44.0),
            welcome_rules = px(20.0),
            welcome_details = px(13.0),
            welcome_feedback = px(13.0),
            end_message = px(32.0),
            btn_gold = px(22.0),
            panel_padding_y = px(32.0),
            panel_padding_x = px(56.0),
            btn_gold_padding_y = px(8.0),
            btn_gold_padding_x = px(36.0),
            btn_gold_min_height = px(44.0),
            currency_btn = px(16.0),
            currency_btn_min_height = px(30.0),
            currency_btn_padding_y = px(2.0),
            currency_btn_padding_x = px(10.0),
            timer_label = px(24.0),
        )
    }

    /// Build the widget tree in code, at design coordinates scaled with
    /// the window.
    pub(crate) fn build(window: &MillionaireQuizWindow) -> Widgets {
        // The tests build windows directly, without calling `activate`,
        // so register the compiled-in resources here too. The log filter
        // covers every window: the app's and the tests'.
        crate::ensure_resources_registered();
        crate::quiet_transient_measure_warnings();

        window.set_title(Some("Millionaire Quiz"));
        window.set_default_size(1298, 720);
        window.set_icon_name(Some(crate::APPLICATION_ID));

        // AdwApplicationWindow does not support GtkWindow titlebars, so the
        // header bar is a plain child of a vertical box that holds the game
        // layout. The Help menu (top right) is a MenuButton with a menu
        // model: How to Play, About and Quit.
        let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let header = gtk::HeaderBar::new();
        let menu_button = gtk::MenuButton::new();
        menu_button.set_icon_name("open-menu-symbolic");
        menu_button.set_tooltip_text(Some("Main menu"));
        menu_button.set_menu_model(Some(&Self::main_menu()));
        // MenuButton is not focusable by default: without this the
        // keyboard skips the burger menu entirely.
        menu_button.set_focusable(true);
        header.pack_end(&menu_button);
        content.append(&header);

        // The board is a widget the layout manager arranges the
        // children on. It expands to fill the window at any size; the
        // layout scales the children with it.
        let board = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        board.add_css_class("board");
        board.set_hexpand(true);
        board.set_vexpand(true);
        let layout = BoardLayout::new();
        board.set_layout_manager(Some(layout.clone().upcast::<gtk::LayoutManager>()));

        // The counter sits above the ladder, horizontally centered on
        // the ladder's center in both layouts: the box spans exactly
        // the ladder's x range and the text is centered in it.
        let lbl_money = gtk::Label::new(Some("£0"));
        lbl_money.set_xalign(0.5);
        lbl_money.add_css_class("lbl-money");
        Self::place(
            &board,
            &layout,
            &lbl_money,
            Rect {
                x: 1093.0,
                y: 89.0,
                width: 190.0,
                height: 48.0,
            },
            Rect {
                x: 1093.0,
                y: 47.0,
                width: 190.0,
                height: 48.0,
            },
        );

        // The money ladder: the prize for each question, highest at the
        // top. `set_ladder` fills it with the running game's questions;
        // the current question's rung is highlighted in
        // `show_current_question`.
        let ladder = gtk::Box::new(gtk::Orientation::Vertical, 0);
        ladder.add_css_class("ladder");
        let lbl_ladder = RefCell::new(Vec::new());
        // In the portrait layout the ladder runs down the full right
        // side, so it stays visible in a tall window, balanced
        // between the window edge and the answer buttons (ending in
        // line with the portrait answers at 1360). The landscape
        // ladder hugs its rungs - 15 labels with a little breathing
        // room - while its bottom stays inline with the answer
        // section: y 152 + 500 = 652. Both designs keep the walk-away
        // icon's 15 design px margin off the window's right edge.
        // When the board is taller than the design, the ladder
        // stretches over the extra space.
        Self::place_stretch(
            &board,
            &layout,
            &ladder,
            Rect {
                x: 1093.0,
                y: 152.0,
                width: 190.0,
                height: 500.0,
            },
            Rect {
                x: 1093.0,
                y: 110.0,
                width: 190.0,
                height: 1250.0,
            },
        );

        let lbl_lifeline_answer = gtk::Label::new(None);
        lbl_lifeline_answer.set_justify(gtk::Justification::Center);
        lbl_lifeline_answer.set_wrap(true);
        lbl_lifeline_answer.add_css_class("lbl-lifeline-answer");
        lbl_lifeline_answer.set_visible(false);
        // The lifeline message hangs 40 design px above the
        // question's top edge in both layouts (the landscape spacing):
        // when the question grows, the message rides up with it
        // instead of being covered.
        Self::place_above_question(
            &board,
            &layout,
            &lbl_lifeline_answer,
            Rect {
                x: 368.0,
                y: 240.0,
                width: 337.0,
                height: 64.0,
            },
            Rect {
                x: 180.0,
                y: 714.0,
                width: 720.0,
                height: 90.0,
            },
            40.0,
        );

        let btn_fifty_fifty = Self::lifeline_button("btn-lifeline-fifty-fifty");
        let lbl_fifty_fifty = gtk::Label::new(Some("50:50"));
        lbl_fifty_fifty.add_css_class("lbl-lifeline-50-50");
        btn_fifty_fifty.set_child(Some(&lbl_fifty_fifty));
        Self::place(
            &board,
            &layout,
            &btn_fifty_fifty,
            Rect {
                x: 80.0,
                y: 40.0,
                width: 61.0,
                height: 61.0,
            },
            Rect {
                x: 80.0,
                y: 40.0,
                width: 61.0,
                height: 61.0,
            },
        );
        let icon_call = Self::lifeline_icon("icon-phone.png");
        let icon_audience = Self::lifeline_icon("icon-audience.png");
        let btn_call = Self::lifeline_button("btn-lifeline-call");
        btn_call.set_child(Some(&icon_call));
        Self::place(
            &board,
            &layout,
            &btn_call,
            Rect {
                x: 200.0,
                y: 40.0,
                width: 61.0,
                height: 61.0,
            },
            Rect {
                x: 200.0,
                y: 40.0,
                width: 61.0,
                height: 61.0,
            },
        );
        let btn_audience = Self::lifeline_button("btn-lifeline-audience");
        btn_audience.set_child(Some(&icon_audience));
        Self::place(
            &board,
            &layout,
            &btn_audience,
            Rect {
                x: 320.0,
                y: 40.0,
                width: 61.0,
                height: 61.0,
            },
            Rect {
                x: 320.0,
                y: 40.0,
                width: 61.0,
                height: 61.0,
            },
        );

        // Walk away: stop before answering the current question and keep
        // the prize of the last correct answer. A small icon button in
        // the window's top right corner, 15 design px off both edges,
        // its meaning spelled out by the tooltip.
        let icon_walk_away = gtk::Image::from_icon_name("system-log-out-symbolic");
        icon_walk_away.set_pixel_size(18);
        let btn_walk_away = Self::lifeline_button("btn-lifeline-walk-away");
        btn_walk_away.set_child(Some(&icon_walk_away));
        btn_walk_away.set_tooltip_text(Some("Walk Away"));
        Self::place(
            &board,
            &layout,
            &btn_walk_away,
            Rect {
                x: 1257.0,
                y: 15.0,
                width: 26.0,
                height: 26.0,
            },
            Rect {
                x: 1257.0,
                y: 15.0,
                width: 26.0,
                height: 26.0,
            },
        );

        // The answer clock sits in the top strip between Walk Away and
        // the money counter, centered on the gap. The strip is free in
        // the portrait design too, so one rect covers both layouts.
        let timer = Timer::new();
        let timer_window = window.downgrade();
        timer.set_timeout_handler(move || {
            if let Some(window) = timer_window.upgrade() {
                window.on_timeout();
            }
        });
        Self::place(
            &board,
            &layout,
            timer.widget(),
            Rect {
                x: 607.0,
                y: 28.0,
                width: 84.0,
                height: 84.0,
            },
            Rect {
                x: 607.0,
                y: 28.0,
                width: 84.0,
                height: 84.0,
            },
        );

        let lbl_question = gtk::Label::new(None);
        lbl_question.set_justify(gtk::Justification::Center);
        lbl_question.set_wrap(true);
        lbl_question.add_css_class("question");
        // The question spans the answer section's width (42..1032 in
        // the landscape design; the portrait rect already matches its
        // answers), so the board reads as one column of content. In
        // the portrait layout the question sits directly above the
        // answer section, like the landscape board: its bottom edge
        // is 16 design px above the first answer row.
        Self::place_question(
            &board,
            &layout,
            &lbl_question,
            Rect {
                x: 42.0,
                y: 414.0,
                width: 990.0,
                height: 90.0,
            },
            Rect {
                x: 60.0,
                y: 914.0,
                width: 950.0,
                height: 240.0,
            },
        );

        let (answer_buttons, answer_labels, letter_labels) =
            Self::build_answer_buttons(&board, &layout);

        // The screens: the welcome page, the game board, and the won /
        // lost / walked-away end screens. The phase (see `game.rs`)
        // drives which page is visible. The end-screen messages are the
        // canonical fallbacks; the game flow sets the real ones.
        let welcome = Self::build_welcome_page();
        let won = Self::build_end_page("Congratulations!");
        let lost = Self::build_end_page("Game over.");
        let walked_away = Self::build_end_page(Self::WALKED_AWAY_TEXT);
        let stack = gtk::Stack::new();
        stack.set_transition_type(gtk::StackTransitionType::Crossfade);
        stack.add_named(&welcome.page, Some("welcome"));
        stack.add_named(&board, Some("game"));
        stack.add_named(&won.page, Some("won"));
        stack.add_named(&lost.page, Some("lost"));
        stack.add_named(&walked_away.page, Some("walked-away"));
        stack.set_visible_child_name("welcome");
        content.append(&stack);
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
        font_provider.load_from_data(&Self::scaled_fonts_css(1.0, false));

        let widgets = Widgets {
            stack,
            board,
            header,
            layout,
            font_provider,
            font_scale: Cell::new(1.0),
            icon_call,
            icon_audience,
            icon_walk_away,
            lbl_money,
            ladder,
            lbl_ladder,
            btn_fifty_fifty,
            btn_call,
            btn_audience,
            lbl_question,
            answer_buttons,
            answer_labels,
            letter_labels,
            portrait: Cell::new(false),
            lbl_lifeline_answer,
            btn_start: welcome.btn_start,
            btn_walk_away,
            welcome_panel: welcome.panel,
            welcome_logo: welcome.logo,
            welcome_rules: welcome.rules,
            welcome_details: welcome.details,
            welcome_feedback: welcome.feedback,
            btn_questions_file: welcome.btn_questions_file,
            currency_buttons: welcome.currency_buttons,
            timer,
            won,
            lost,
            walked_away,
            answer_sound: Sound::new("sounds/click-a.ogg"),
            lifeline_sound: Sound::new("sounds/tap-b.ogg"),
            click_sound: Sound::new("sounds/click-a.ogg"),
            music: Sound::music("sounds/millionaireQuiz.ogg"),
        };

        // The saved currency fills every currency-dependent text (the
        // welcome rules, the initial counter, the walked-away message)
        // and highlights the selector - one path for build time and
        // for later changes.
        widgets.set_currency(window.currency());
        widgets.connect_signals(window);

        widgets
    }

    /// The Help menu model: the entries activate app and window actions
    /// (see `lib.rs` and `window.rs`).
    fn main_menu() -> gtk::gio::Menu {
        let menu = gtk::gio::Menu::new();
        menu.append(Some("How to Play"), Some("win.how-to-play"));
        // The stateful actions render as check items: ticked while
        // the music or the effects play.
        menu.append(Some("Music"), Some("win.toggle-music"));
        menu.append(Some("Effects"), Some("win.toggle-effects"));
        menu.append(Some("Project repository"), Some("win.project-repository"));
        menu.append(Some("About Millionaire Quiz"), Some("app.about"));
        menu.append(Some("Quit"), Some("app.quit"));
        menu
    }

    /// The welcome screen's rules in the canonical currency; the
    /// display currency swaps the £ signs (see `Currency::swap`).
    const RULES_TEXT: &str = "Answer fifteen questions to win £1 million. Three lifelines help\n\
             you along the way: 50:50, phone a friend and ask the audience.\n\
             The first five questions give you 15 seconds each, the next five\n\
             30 seconds, and the final five are untimed. A lifeline restarts the\n\
             clock, and running out of time counts as a wrong answer.\n\
             £1,000 and £32,000 are safe havens: answer wrong after clearing one\n\
             and you still leave with that prize; before them, you leave with £0.\n\
             You can also walk away at any time and keep the prize of your last\n\
             correct answer.";

    /// The walked-away screen's initial message in the canonical
    /// currency, before the game flow replaces it with the actual
    /// prize.
    const WALKED_AWAY_TEXT: &str = "You walk away with £0.";

    /// The extra notes the How to Play entry adds below the rules:
    /// what the game does with the currency choice and the questions
    /// file when they cannot be used. No currency symbols on purpose:
    /// the text names the behaviour, not the amounts.
    /// The extra notes the How to Play entry adds below the rules:
    /// what the game does with the currency choice and the questions
    /// file when they cannot be used. Kept to two lines so the panel
    /// still fits the board (see `welcome_panel_fits_the_window_at_any_size`).
    /// No currency symbols on purpose: the text names the behaviour,
    /// not the amounts.
    const DETAILS_TEXT: &str = "Your currency choice is saved for the next launch; an unreadable \
         preference file falls back to dollars. An unreadable questions file \
         is ignored with a warning and the built-in questions play.";

    /// The welcome page: the game title, the rules, the currency
    /// selector and the Start button, over a dimmed backdrop and on a
    /// navy panel. The panel's pieces are sized to fit the design board
    /// (673px tall) at scale 1 and scale with the window like the
    /// board, so the panel always fits: at the design size, maximized,
    /// and in a snapped window.
    fn build_welcome_page() -> WelcomePage {
        let title = gtk::Label::new(Some("Millionaire Quiz"));
        title.add_css_class("welcome-title");
        title.set_halign(gtk::Align::Center);

        let logo = gtk::Image::from_resource(&format!("{RESOURCE_BASE}/img/logo.svg"));
        logo.set_pixel_size(120);
        logo.set_halign(gtk::Align::Center);

        // The rules text is filled by `set_currency`, so it always
        // shows the selected currency.
        let rules = gtk::Label::new(None);
        rules.set_justify(gtk::Justification::Center);
        rules.set_wrap(true);
        rules.add_css_class("welcome-rules");
        rules.set_halign(gtk::Align::Center);

        // The How to Play extras: shown only when the rules page is
        // opened from the burger menu, never on the start page.
        let details = gtk::Label::new(Some(Self::DETAILS_TEXT));
        details.set_justify(gtk::Justification::Center);
        details.set_wrap(true);
        details.add_css_class("welcome-details");
        details.set_halign(gtk::Align::Center);
        details.set_visible(false);

        // The import result: a success line or the first validation
        // errors, in the notes' slot so the panel keeps fitting.
        let feedback = gtk::Label::new(None);
        feedback.set_justify(gtk::Justification::Center);
        feedback.set_wrap(true);
        feedback.set_lines(3);
        feedback.set_ellipsize(gtk::pango::EllipsizeMode::End);
        feedback.set_max_width_chars(72);
        feedback.add_css_class("welcome-feedback");
        feedback.set_halign(gtk::Align::Center);
        feedback.set_visible(false);

        // The controls row: the currency selector (£ / € / $, the
        // active one highlighted in gold) and the questions-file
        // import.
        let currency_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        currency_row.set_halign(gtk::Align::Center);
        let currency_buttons = std::array::from_fn(|index| {
            let currency = Currency::ALL[index];
            let button = gtk::Button::with_label(currency.symbol());
            button.add_css_class("currency-btn");
            button.add_css_class("pill");
            button.set_tooltip_text(Some(currency.name()));
            currency_row.append(&button);
            button
        });
        let btn_questions_file = gtk::Button::with_label("Import questions");
        btn_questions_file.add_css_class("currency-btn");
        btn_questions_file.add_css_class("pill");
        btn_questions_file.set_tooltip_text(Some("Import a questions file"));
        currency_row.append(&btn_questions_file);

        let btn_start = gtk::Button::with_label("Start");
        btn_start.add_css_class("btn-gold");
        btn_start.add_css_class("pill");
        btn_start.set_halign(gtk::Align::Center);

        let panel = gtk::Box::new(gtk::Orientation::Vertical, 18);
        panel.add_css_class("screen-panel");
        panel.append(&logo);
        panel.append(&title);
        panel.append(&rules);
        panel.append(&details);
        panel.append(&feedback);
        panel.append(&currency_row);
        panel.append(&btn_start);

        let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
        page.add_css_class("screen-page");
        page.set_hexpand(true);
        page.set_vexpand(true);
        page.set_valign(gtk::Align::Center);
        page.set_halign(gtk::Align::Center);
        page.append(&panel);

        WelcomePage {
            page,
            btn_start,
            panel,
            logo,
            rules,
            details,
            feedback,
            btn_questions_file,
            currency_buttons,
        }
    }

    /// A centred end screen: `message` over a Play Again / Quit row, on
    /// a navy panel over a dimmed backdrop.
    fn build_end_page(message: &str) -> EndScreen {
        let label = gtk::Label::new(Some(message));
        label.set_justify(gtk::Justification::Center);
        label.set_wrap(true);
        label.add_css_class("end-message");
        label.set_halign(gtk::Align::Center);

        let play_again = gtk::Button::with_label("Play Again");
        play_again.add_css_class("btn-gold");
        play_again.add_css_class("pill");
        let quit = gtk::Button::with_label("Quit");
        quit.add_css_class("pill");

        let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 24);
        buttons.set_halign(gtk::Align::Center);
        buttons.append(&play_again);
        buttons.append(&quit);

        let panel = gtk::Box::new(gtk::Orientation::Vertical, 32);
        panel.add_css_class("screen-panel");
        panel.append(&label);
        panel.append(&buttons);

        let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
        page.add_css_class("screen-page");
        page.set_hexpand(true);
        page.set_vexpand(true);
        page.set_valign(gtk::Align::Center);
        page.set_halign(gtk::Align::Center);
        page.append(&panel);

        EndScreen {
            page,
            message: label,
            play_again,
            quit,
        }
    }

    fn build_answer_buttons(
        board: &gtk::Box,
        layout: &BoardLayout,
    ) -> ([gtk::Button; 4], [gtk::Label; 4], [gtk::Label; 4]) {
        const CLASSES: [&str; 4] = [
            "btn-answer-a",
            "btn-answer-b",
            "btn-answer-c",
            "btn-answer-d",
        ];
        // Landscape: a compact 2x2 block under the question. Portrait:
        // the same 2x2 grid but much taller, filling the bottom of a
        // tall window.
        // The portrait rows end at y 1360, in line with the bottom of
        // the ladder (110 + 1250).
        const RECTS: [DesignRects; 4] = [
            (
                Rect {
                    x: 42.0,
                    y: 520.0,
                    width: 480.0,
                    height: 60.0,
                },
                Rect {
                    x: 60.0,
                    y: 1170.0,
                    width: 470.0,
                    height: 90.0,
                },
            ),
            (
                Rect {
                    x: 552.0,
                    y: 520.0,
                    width: 480.0,
                    height: 60.0,
                },
                Rect {
                    x: 540.0,
                    y: 1170.0,
                    width: 470.0,
                    height: 90.0,
                },
            ),
            (
                Rect {
                    x: 42.0,
                    y: 592.0,
                    width: 480.0,
                    height: 60.0,
                },
                Rect {
                    x: 60.0,
                    y: 1270.0,
                    width: 470.0,
                    height: 90.0,
                },
            ),
            (
                Rect {
                    x: 552.0,
                    y: 592.0,
                    width: 480.0,
                    height: 60.0,
                },
                Rect {
                    x: 540.0,
                    y: 1270.0,
                    width: 470.0,
                    height: 90.0,
                },
            ),
        ];

        let labels: [gtk::Label; 4] = std::array::from_fn(|_| {
            let label = gtk::Label::new(None);
            label.set_halign(gtk::Align::Start);
            label
        });
        // The letter badges show the bare letter; `apply_letter_style`
        // switches them to the portrait sizing when the board becomes
        // taller than wide.
        let letters: [gtk::Label; 4] = std::array::from_fn(|index| {
            let letter = gtk::Label::new(Some(&format!("{}", answer_letter(index))));
            letter.add_css_class("answer-letter");
            letter
        });
        let buttons: [gtk::Button; 4] = std::array::from_fn(|index| {
            // The button shows the answer letter followed by the
            // answer text.
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            row.set_halign(gtk::Align::Start);
            row.append(&letters[index]);
            row.append(&labels[index]);

            let button = gtk::Button::new();
            button.set_child(Some(&row));
            button.add_css_class("btn-answer");
            button.add_css_class(CLASSES[index]);
            // The answers keep the design bottom when the board is
            // taller than the design.
            Self::place_bottom(board, layout, &button, RECTS[index].0, RECTS[index].1);
            button
        });

        (buttons, labels, letters)
    }

    fn lifeline_button(class: &str) -> gtk::Button {
        let button = gtk::Button::new();
        button.add_css_class("btn-lifeline");
        button.add_css_class(class);
        button
    }

    fn lifeline_icon(file: &str) -> gtk::Image {
        let image = gtk::Image::from_resource(&format!("{RESOURCE_BASE}/img/{file}"));
        image.set_pixel_size(34);
        image
    }

    fn connect_signals(&self, window: &MillionaireQuizWindow) {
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

        let window_start = window.downgrade();
        self.btn_start.connect_clicked(move |_| {
            if let Some(window) = window_start.upgrade() {
                window.widgets().click_sound.play();
                // Mid-game the button reads Continue: return to the
                // suspended game. Otherwise Start begins a new game.
                if window.state().borrow().phase() == Phase::Playing {
                    window.set_phase(Phase::Playing);
                } else {
                    window.start_game();
                }
            }
        });

        let window_walk_away = window.downgrade();
        self.btn_walk_away.connect_clicked(move |_| {
            if let Some(window) = window_walk_away.upgrade() {
                window.walk_away();
            }
        });

        for (index, button) in self.currency_buttons.iter().enumerate() {
            let window_currency = window.downgrade();
            button.connect_clicked(move |_| {
                if let Some(window) = window_currency.upgrade() {
                    window.widgets().click_sound.play();
                    window.select_currency(Currency::ALL[index]);
                }
            });
        }

        let window_questions = window.downgrade();
        self.btn_questions_file.connect_clicked(move |_| {
            if let Some(window) = window_questions.upgrade() {
                window.widgets().click_sound.play();
                window.select_questions_file();
            }
        });

        for play_again in [
            &self.won.play_again,
            &self.lost.play_again,
            &self.walked_away.play_again,
        ] {
            let window_again = window.downgrade();
            play_again.connect_clicked(move |_| {
                if let Some(window) = window_again.upgrade() {
                    window.widgets().click_sound.play();
                    window.restart_game();
                }
            });
        }

        // The Quit buttons play the click, then activate the app's
        // quit action after a beat so the click can be heard before
        // the app (and its sound pipeline) goes away.
        for quit in [&self.won.quit, &self.lost.quit, &self.walked_away.quit] {
            let window_quit = window.downgrade();
            quit.connect_clicked(move |_| {
                if let Some(window) = window_quit.upgrade() {
                    window.widgets().click_sound.play();
                    let window_quit = window.downgrade();
                    gtk::glib::timeout_add_local_once(Duration::from_millis(200), move || {
                        if let Some(window) = window_quit.upgrade() {
                            let _ = WidgetExt::activate_action(&window, "app.quit", None);
                        }
                    });
                }
            });
        }
    }
}
