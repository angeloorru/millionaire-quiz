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
pub use crate::game::{GameState, Phase, CORRECT_CLASSES, INCORRECT_CLASSES};
pub use crate::questions::answer_letter;
pub use crate::widgets::Widgets;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct MillionaireQuizWindow {
        pub widgets: std::cell::OnceCell<Widgets>,
        pub state: RefCell<GameState>,
        /// The window size the last font update was scheduled for.
        last_size: Cell<(i32, i32)>,
        /// The pending verdict timer (see `game.rs::after`), canceled
        /// when a game is abandoned or restarted.
        pub pending_timer: RefCell<Option<glib::SourceId>>,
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

        window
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

    /// The pending verdict timer, canceled when a game is abandoned
    /// through the How to Play menu or restarted.
    #[doc(hidden)]
    pub fn pending_timer(&self) -> &RefCell<Option<glib::SourceId>> {
        &self.imp().pending_timer
    }

    /// The current font scale (board width / design width). Used by the
    /// tests to observe the dynamic font sizing.
    #[doc(hidden)]
    pub fn font_scale(&self) -> f64 {
        self.widgets().font_scale()
    }
}
