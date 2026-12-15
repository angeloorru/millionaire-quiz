//! The game's widgets: the UI tree, built in code at design
//! coordinates that scale with the window. The `Widgets` aggregate
//! lives here with the build orchestration and the signal wiring;
//! the pieces come from the submodules: the board widgets (`board`),
//! the welcome page (`welcome`), the end screens (`end_screen`) and
//! the scaled style generation (`styles`).

mod board;
pub(crate) mod confetti;
mod end_screen;
mod scale_page;
pub(crate) mod settings_panel;
pub(crate) mod stats;
mod styles;
mod welcome;

use adw::prelude::*;
use std::cell::{Cell, RefCell};
use std::time::Duration;

use board::BoardPieces;
pub use confetti::Confetti;
pub(crate) use scale_page::ScalePageLayout;
use welcome::WelcomePage;

use crate::board_layout::BoardLayout;
use crate::questions::Question;
use crate::settings::Currency;
use crate::sound::Sound;
use crate::timer::Timer;
use crate::window::MillionaireQuizWindow;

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
    /// The scale the current styles were generated for, quantized to
    /// whole-percent steps (see `update_font_scale`).
    font_scale: Cell<f64>,
    /// The CSS the provider currently carries, so an identical
    /// regenerated stylesheet can skip the reload and its full-tree
    /// re-measure.
    font_css: RefCell<Option<String>>,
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
    pub won: end_screen::EndScreen,
    pub lost: end_screen::EndScreen,
    pub walked_away: end_screen::EndScreen,
    /// The statistics page, refreshed on every open.
    pub stats: stats::StatsPage,
    /// The confetti that falls behind the won screen's panel.
    pub confetti: Confetti,
    /// The click sound, rebuilt and replayed on each answer.
    pub(crate) answer_sound: Sound,
    /// The tap sound, rebuilt and replayed on each lifeline use.
    pub(crate) lifeline_sound: Sound,
    /// The UI click sound: the same click as the answers, played when
    /// the welcome and end screen buttons are pressed. A separate
    /// instance, so a button click never cuts an answer click short.
    pub(crate) click_sound: Sound,
    /// The "Well done" applause played when an answer turns out right.
    pub(crate) well_done_sound: Sound,
    /// The full applause played when a safe haven is cleared.
    pub(crate) well_done_full_sound: Sound,
    /// The crowd cheer played when the game is won.
    pub(crate) win_sound: Sound,
    /// The lose trumpet played when an answer turns out wrong.
    pub(crate) wrong_answer_sound: Sound,
    /// The time-warning track played while the clock is in its red
    /// last third.
    pub(crate) timeout_warning_sound: Sound,
    /// The looping background music, restarted on every new game.
    pub(crate) music: Sound,
}

impl Widgets {
    /// The display-wide scaled-font provider, unregistered when the
    /// window closes (see `MillionaireQuizWindow::close_request`).
    pub(crate) fn font_provider(&self) -> &gtk::CssProvider {
        &self.font_provider
    }

    /// The answer letter badges, paired with the answers when the
    /// buttons announce themselves (see `game.rs`).
    pub(crate) fn letter_labels(&self) -> &[gtk::Label; 4] {
        &self.letter_labels
    }

    /// Mute or unmute every effect sound in one place: the answer
    /// click, the lifeline tap, the button clicks, the well-done
    /// applause (short and full), the lose trumpet, the time warning
    /// and the win cheer. The music is a separate switch.
    pub(crate) fn set_effects_muted(&self, muted: bool) {
        self.answer_sound.set_muted(muted);
        self.lifeline_sound.set_muted(muted);
        self.click_sound.set_muted(muted);
        self.well_done_sound.set_muted(muted);
        self.well_done_full_sound.set_muted(muted);
        self.win_sound.set_muted(muted);
        self.wrong_answer_sound.set_muted(muted);
        self.timeout_warning_sound.set_muted(muted);
    }

    /// The design size of the game area: 1298x673 design pixels, the
    /// shape the default window opens at (plus the header bar's height
    /// on top). All coordinates below use this coordinate space and
    /// are converted to fractions, so the board scales with the
    /// window. Public (doc-hidden) for the tests.
    #[doc(hidden)]
    pub const DESIGN_WIDTH: f64 = styles::DESIGN_WIDTH;

    /// The design height of the game area, public (doc-hidden) for the
    /// tests.
    #[doc(hidden)]
    pub const DESIGN_HEIGHT: f64 = styles::DESIGN_HEIGHT;

    /// The design height of the portrait board: the layout used when
    /// the board is taller than wide, the shape a window manager snap
    /// to half a monitor leaves behind. The width matches the
    /// landscape design, so the generated font sizes work for both.
    /// Public (doc-hidden) for the tests.
    #[doc(hidden)]
    pub const PORTRAIT_DESIGN_HEIGHT: f64 = styles::PORTRAIT_DESIGN_HEIGHT;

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

    /// The current well-done stream. A fresh one is built on each play;
    /// the tests use the identity to pin that behaviour. Public
    /// (doc-hidden) for the tests.
    #[doc(hidden)]
    pub fn well_done_sound(&self) -> gtk::MediaFile {
        self.well_done_sound.stream()
    }

    /// The current full-applause stream, like `well_done_sound`.
    /// Public (doc-hidden) for the tests.
    #[doc(hidden)]
    pub fn well_done_full_sound(&self) -> gtk::MediaFile {
        self.well_done_full_sound.stream()
    }

    /// The current win cheer stream, like `well_done_sound`. Public
    /// (doc-hidden) for the tests.
    #[doc(hidden)]
    pub fn win_sound(&self) -> gtk::MediaFile {
        self.win_sound.stream()
    }

    /// The current lose trumpet stream, like `well_done_sound`. Public
    /// (doc-hidden) for the tests.
    #[doc(hidden)]
    pub fn wrong_answer_sound(&self) -> gtk::MediaFile {
        self.wrong_answer_sound.stream()
    }

    /// The current time-warning stream, like `well_done_sound`. Public
    /// (doc-hidden) for the tests.
    #[doc(hidden)]
    pub fn timeout_warning_sound(&self) -> gtk::MediaFile {
        self.timeout_warning_sound.stream()
    }

    /// Whether the music is muted by the window menu toggle. Public
    /// (doc-hidden) for the tests: the test run is silent, so a
    /// volume check could not tell muted and unmuted apart.
    #[doc(hidden)]
    pub fn music_muted(&self) -> bool {
        self.music.is_muted()
    }

    /// Refresh the statistics page's rows from the cached
    /// statistics.
    pub(crate) fn refresh_statistics(&self) {
        self.stats.refresh(&crate::stats::snapshot());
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
    /// answer click, the lifeline tap, the button clicks, the
    /// well-done applause (short and full), the lose trumpet, the
    /// time warning and the win cheer. Public (doc-hidden) for the
    /// tests, like `music_muted`.
    #[doc(hidden)]
    pub fn effects_muted(&self) -> bool {
        self.answer_sound.is_muted()
            && self.lifeline_sound.is_muted()
            && self.click_sound.is_muted()
            && self.well_done_sound.is_muted()
            && self.well_done_full_sound.is_muted()
            && self.win_sound.is_muted()
            && self.wrong_answer_sound.is_muted()
            && self.timeout_warning_sound.is_muted()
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
            .set_text(&currency.swap(welcome::RULES_TEXT));
        self.lbl_money.set_text(&currency.swap("£0"));
        self.walked_away
            .message
            .set_text(&currency.swap(end_screen::WALKED_AWAY_TEXT));
        for (button, candidate) in self.currency_buttons.iter().zip(Currency::ALL) {
            if candidate == currency {
                button.add_css_class("current");
            } else {
                button.remove_css_class("current");
            }
            // The selection is CSS state otherwise invisible to
            // assistive technology: the chosen currency reports
            // itself as selected.
            button.update_state(&[gtk::accessible::State::Selected(Some(
                candidate == currency,
            ))]);
        }
    }

    /// The board uses the portrait layout when it is taller than
    /// wide: a window manager snap to half a monitor leaves exactly
    /// such a shape. Public (doc-hidden) for the tests.
    #[doc(hidden)]
    pub fn is_portrait(width: f64, height: f64) -> bool {
        styles::is_portrait(width, height)
    }

    /// The design height for the active layout.
    pub(crate) fn design_height(portrait: bool) -> f64 {
        styles::design_height(portrait)
    }

    /// The scale that maps the active design board onto a board of
    /// `width` x `height` without distorting it: the smaller of the
    /// two axis scales. `BoardLayout::allocate` uses the same formula
    /// and centers the content, so the styles and the geometry always
    /// agree, whatever the window's aspect ratio. Public (doc-hidden)
    /// for the tests.
    #[doc(hidden)]
    pub fn uniform_scale(width: f64, height: f64, portrait: bool) -> f64 {
        styles::uniform_scale(width, height, portrait)
    }

    /// The content's minimum size: the header bar over the stack's
    /// visible page. The window's measure override reports this as
    /// the window minimum, so the window manager can never shrink the
    /// window below what its content needs. The pages scale with the
    /// window, so the minimum shrinks as the window does.
    pub(crate) fn content_minimum(&self, orientation: gtk::Orientation) -> i32 {
        let header = self.header.measure(orientation, -1).0;
        let stack = self.stack.measure(orientation, -1).0;
        if orientation == gtk::Orientation::Horizontal {
            header.max(stack)
        } else {
            header + stack
        }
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
        // Quantized to whole-percent steps: the styles (and the text
        // re-measure) only change when the scale crosses a step
        // boundary, so a resize no longer re-applies them every
        // frame. The rounded font sizes used to flip-flop between
        // adjacent pixel values frame by frame, which read as a font
        // flicker while the window moved.
        let new_scale = (Self::uniform_scale(board_w, board_h, portrait) * 100.0).round() / 100.0;
        let mode_changed = portrait != self.portrait.get();
        if new_scale == self.font_scale.get() && !mode_changed {
            return;
        }
        self.font_scale.set(new_scale);
        self.portrait.set(portrait);
        self.apply_letter_style(portrait);
        let css = styles::scaled_fonts_css(new_scale, portrait);
        // A whole-percent step does not always change a rounded font
        // size: skip the reload (and the style invalidation it
        // triggers) when the stylesheet is identical.
        if self.font_css.borrow().as_deref() != Some(&css) {
            self.font_provider.load_from_data(&css);
            *self.font_css.borrow_mut() = Some(css);
        }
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
        self.stats.scale_spacing(new_scale);
        self.won.scale_spacing(new_scale);
        self.lost.scale_spacing(new_scale);
        self.walked_away.scale_spacing(new_scale);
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
        // model: How to Play, Statistics, Settings, the repository link
        // and About.
        let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let header = gtk::HeaderBar::new();
        let menu_button = gtk::MenuButton::new();
        menu_button.set_icon_name("open-menu-symbolic");
        menu_button.set_tooltip_text(Some("Main menu"));
        // The tooltip is the mouse hint; the accessible label is what
        // a screen reader announces.
        menu_button.update_property(&[gtk::accessible::Property::Label("Main menu")]);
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

        let BoardPieces {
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
            lbl_lifeline_answer,
            btn_walk_away,
            timer,
        } = board::build_board(&board, &layout, window);
        let WelcomePage {
            page: welcome_page,
            btn_start,
            panel: welcome_panel,
            logo: welcome_logo,
            rules: welcome_rules,
            details: welcome_details,
            feedback: welcome_feedback,
            btn_questions_file,
            currency_buttons,
        } = welcome::build_welcome_page();

        // The screens: the welcome page, the game board, and the won /
        // lost / walked-away end screens. The phase (see `game.rs`)
        // drives which page is visible. The end-screen messages are the
        // canonical fallbacks; the game flow sets the real ones.
        let won = end_screen::build_end_page("Congratulations!");
        let lost = end_screen::build_end_page("Game over.");
        let walked_away = end_screen::build_end_page(end_screen::WALKED_AWAY_TEXT);
        let stats_page = stats::build_stats_page();
        // The confetti falls behind the won screen's panel: the
        // overlay's base fills the page, the panel overlays it.
        let confetti = Confetti::new();
        confetti.set_hexpand(true);
        confetti.set_vexpand(true);
        let won_page = gtk::Overlay::new();
        won_page.set_child(Some(&confetti));
        won_page.add_overlay(&won.page);
        let stack = gtk::Stack::new();
        stack.set_transition_type(gtk::StackTransitionType::Crossfade);
        stack.add_named(&welcome_page, Some("welcome"));
        stack.add_named(&board, Some("game"));
        stack.add_named(&won_page, Some("won"));
        stack.add_named(&lost.page, Some("lost"));
        stack.add_named(&walked_away.page, Some("walked-away"));
        stack.add_named(&stats_page.page, Some("stats"));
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
                gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }
        // Design scale 1 until the board is allocated.
        let initial_css = styles::scaled_fonts_css(1.0, false);
        font_provider.load_from_data(&initial_css);

        let widgets = Widgets {
            stack,
            board,
            header,
            layout,
            font_provider,
            font_scale: Cell::new(1.0),
            font_css: RefCell::new(Some(initial_css)),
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
            btn_start,
            btn_walk_away,
            welcome_panel,
            welcome_logo,
            welcome_rules,
            welcome_details,
            welcome_feedback,
            btn_questions_file,
            currency_buttons,
            timer,
            won,
            lost,
            walked_away,
            stats: stats_page,
            confetti,
            answer_sound: Sound::new("sounds/click-a.ogg"),
            lifeline_sound: Sound::new("sounds/tap-b.ogg"),
            click_sound: Sound::new("sounds/click-a.ogg"),
            well_done_sound: Sound::new("sounds/wellDone.ogg"),
            well_done_full_sound: Sound::new("sounds/wellDone-full.ogg"),
            win_sound: Sound::new("sounds/winCrowdCheering.ogg"),
            wrong_answer_sound: Sound::new("sounds/losetrumpet.ogg"),
            timeout_warning_sound: Sound::new("sounds/timeout.ogg"),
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
        menu.append(Some("Statistics"), Some("win.statistics"));
        // The sound switches live in the Settings panel the action
        // opens (see `window.rs::open_settings_panel`).
        menu.append(Some("Settings"), Some("win.settings"));
        menu.append(Some("Project repository"), Some("win.project-repository"));
        menu.append(Some("About Millionaire Quiz"), Some("app.about"));
        // The standard quit action, like Ctrl+Q and closing the
        // window.
        menu.append(Some("Quit"), Some("app.quit"));
        menu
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
                window.start_or_continue();
            }
        });

        let window_stats_start = window.downgrade();
        self.stats.btn_start.connect_clicked(move |_| {
            if let Some(window) = window_stats_start.upgrade() {
                window.widgets().click_sound.play();
                window.start_or_continue();
            }
        });

        let window_stats_clear = window.downgrade();
        self.stats.btn_clear.connect_clicked(move |_| {
            if let Some(window) = window_stats_clear.upgrade() {
                window.widgets().click_sound.play();
                window.confirm_clear_statistics();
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
