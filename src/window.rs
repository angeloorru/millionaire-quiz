// The game window: the subclass boilerplate and the test accessors.
//
// The pieces live in their own modules: the widget tree in
// `widgets.rs`, the game flow in `game.rs`, the board layout in
// `board_layout.rs` and the sounds in `sound.rs`. Everything stays
// reachable from here so the library's public surface is unchanged.

use adw::prelude::*;
use adw::subclass::prelude::*;
use gtk::glib;
use std::cell::{Cell, RefCell};

pub use crate::board_layout::BoardLayout;
pub use crate::game::{time_limit, GameState, Phase, CORRECT_CLASSES, INCORRECT_CLASSES};
pub use crate::questions::answer_letter;
pub use crate::settings::{Currency, Settings};
pub use crate::widgets::Widgets;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct MillionaireQuizWindow {
        pub widgets: std::cell::OnceCell<Widgets>,
        pub state: RefCell<GameState>,
        /// The currency prizes are displayed in: loaded from the
        /// settings file when the window is built and changed by the
        /// welcome screen's selector.
        pub currency: Cell<Currency>,
        /// The window size the last font update was scheduled for.
        last_size: Cell<(i32, i32)>,
        /// The pending verdict timer (see `game.rs::after`), canceled
        /// when a game is abandoned or restarted.
        pub pending_timer: RefCell<Option<glib::SourceId>>,
        /// The burger menu's Music toggle, created in `new()`.
        pub music_toggle: std::cell::OnceCell<gtk::gio::SimpleAction>,
        /// The burger menu's Effects toggle, created in `new()`.
        pub effects_toggle: std::cell::OnceCell<gtk::gio::SimpleAction>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for MillionaireQuizWindow {
        const NAME: &'static str = "MillionaireQuizWindow";
        type Type = super::MillionaireQuizWindow;
        type ParentType = adw::ApplicationWindow;
    }

    impl ObjectImpl for MillionaireQuizWindow {
        fn constructed(&self) {
            self.parent_constructed();
            let obj = self.obj();
            // The welcome screen shows the saved currency from the
            // moment it is built.
            self.currency.set(Settings::load().currency);
            let widgets = Widgets::build(&obj);
            // The window opens on the welcome screen; the Start button
            // begins the game. The music starts right away.
            widgets.music.play();
            assert!(
                self.widgets.set(widgets).is_ok(),
                "widgets are built only once in constructed()"
            );
        }
    }

    impl WidgetImpl for MillionaireQuizWindow {
        /// The window's natural size is the design size, so it opens
        /// unscaled. The children scale with the allocation, so their
        /// natural sizes (which grow with the scaled fonts) must not
        /// feed back into the window's size negotiation — that would
        /// make the window resize itself whenever the fonts are
        /// rescaled or the question changes, zooming forever.
        ///
        /// The minimum is much smaller than the design size, though: a
        /// window manager clamps a side snap to the minimum, and a
        /// minimum at the design width makes a right snap keep the
        /// design width while anchoring the window's left edge at the
        /// half-monitor mark — pushing the window's right edge (and
        /// the header bar's menu button) off the monitor. A smaller
        /// minimum lets the snap resize the window, and the board
        /// letterboxes the content.
        fn measure(&self, orientation: gtk::Orientation, _for_size: i32) -> (i32, i32, i32, i32) {
            let (minimum, natural) = if orientation == gtk::Orientation::Horizontal {
                (480, 1298)
            } else {
                (320, 720)
            };
            (minimum, natural, -1, -1)
        }

        fn size_allocate(&self, width: i32, height: i32, baseline: i32) {
            // Refresh the scaled styles for the new window size before
            // the children are allocated, so the text never measures
            // with stale styles (which produced transient warnings and
            // clipping). Internal relayouts keep the window size and
            // must not trigger a new update.
            if self.last_size.replace((width, height)) != (width, height) {
                if let Some(widgets) = self.widgets.get() {
                    widgets.update_font_scale(width, height);
                }
            }
            self.parent_size_allocate(width, height, baseline);
        }
    }
    impl WindowImpl for MillionaireQuizWindow {}
    impl ApplicationWindowImpl for MillionaireQuizWindow {}
    impl AdwApplicationWindowImpl for MillionaireQuizWindow {}
}

glib::wrapper! {
    pub struct MillionaireQuizWindow(ObjectSubclass<imp::MillionaireQuizWindow>)
        @extends adw::ApplicationWindow, gtk::ApplicationWindow, gtk::Window, gtk::Widget,
        @implements gtk::gio::ActionGroup, gtk::gio::ActionMap,
                    gtk::Buildable, gtk::ConstraintTarget,
                    gtk::Native, gtk::Root, gtk::ShortcutManager;
}

impl MillionaireQuizWindow {
    pub fn new(app: &adw::Application) -> Self {
        let window: Self = glib::Object::builder().property("application", app).build();

        // The Help menu's "How to Play" entry shows the rules page.
        // Mid-game the running game is suspended and Continue brings
        // it back; see `game.rs::show_how_to_play`.
        let how_to_play = gtk::gio::SimpleAction::new("how-to-play", None);
        let window_weak = window.downgrade();
        how_to_play.connect_activate(move |_, _| {
            if let Some(window) = window_weak.upgrade() {
                window.show_how_to_play();
            }
        });
        window.add_action(&how_to_play);

        // The burger menu's Music and Effects toggles: separate, so
        // the background track and the click/tap sounds mute
        // independently. Enabled only while the game runs (see
        // `set_phase`), so on the welcome and end screens the entries
        // are insensitive.
        let toggle_music = Self::add_sound_toggle(&window, "toggle-music", |window, enabled| {
            window.widgets().music.set_muted(!enabled);
        });
        let toggle_effects =
            Self::add_sound_toggle(&window, "toggle-effects", |window, enabled| {
                window.widgets().answer_sound.set_muted(!enabled);
                window.widgets().lifeline_sound.set_muted(!enabled);
            });
        assert!(
            window.imp().music_toggle.set(toggle_music).is_ok(),
            "the music toggle is created only once in new()"
        );
        assert!(
            window.imp().effects_toggle.set(toggle_effects).is_ok(),
            "the effects toggle is created only once in new()"
        );

        window
    }

    /// A stateful toggle action for the burger menu's sound entries:
    /// `apply` receives the window and the requested state. Disabled
    /// until the game starts — `set_phase` enables the entries during
    /// play.
    fn add_sound_toggle(
        window: &Self,
        name: &'static str,
        apply: impl Fn(&Self, bool) + 'static,
    ) -> gtk::gio::SimpleAction {
        let action = gtk::gio::SimpleAction::new_stateful(name, None, &true.to_variant());
        let window_weak = window.downgrade();
        action.connect_change_state(move |action, value| {
            let enabled = value.and_then(|value| value.get::<bool>()).unwrap_or(true);
            action.set_state(&enabled.to_variant());
            if let Some(window) = window_weak.upgrade() {
                apply(&window, enabled);
            }
        });
        action.set_enabled(false);
        window.add_action(&action);
        action
    }

    /// The game's widgets, for UI customization and for tests.
    pub fn widgets(&self) -> &Widgets {
        self.imp()
            .widgets
            .get()
            .expect("widgets are built in constructed()")
    }

    /// The currency prizes are displayed in.
    pub(crate) fn currency(&self) -> Currency {
        self.imp().currency.get()
    }

    /// Change the display currency, refresh the visible texts and
    /// persist the choice. A failed save only warns: the choice still
    /// applies for this run.
    pub(crate) fn select_currency(&self, currency: Currency) {
        if self.currency() == currency {
            return;
        }
        self.imp().currency.set(currency);
        self.widgets().set_currency(currency);
        if let Err(error) = (Settings { currency }).save() {
            eprintln!("Could not save the currency preference: {error}");
        }
    }

    /// The mutable game state (number of the current question, lock
    /// state). Used by the integration tests to inspect and set up
    /// game situations.
    #[doc(hidden)]
    pub fn state(&self) -> &RefCell<GameState> {
        &self.imp().state
    }

    /// The pending verdict timer, canceled when a game is abandoned
    /// through the How to Play menu or restarted.
    #[doc(hidden)]
    pub fn pending_timer(&self) -> &RefCell<Option<glib::SourceId>> {
        &self.imp().pending_timer
    }

    /// The burger menu's Music toggle action.
    #[doc(hidden)]
    pub fn music_toggle(&self) -> &gtk::gio::SimpleAction {
        self.imp()
            .music_toggle
            .get()
            .expect("the music toggle is created in new()")
    }

    /// The burger menu's Effects toggle action.
    #[doc(hidden)]
    pub fn effects_toggle(&self) -> &gtk::gio::SimpleAction {
        self.imp()
            .effects_toggle
            .get()
            .expect("the effects toggle is created in new()")
    }

    /// The current font scale (board width / design width). Used by the
    /// tests to observe the dynamic font sizing.
    #[doc(hidden)]
    pub fn font_scale(&self) -> f64 {
        self.widgets().font_scale()
    }
}
