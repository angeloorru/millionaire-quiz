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
            assert!(
                self.widgets.set(widgets).is_ok(),
                "widgets are built only once in constructed()"
            );
            // The window opens on the welcome screen; the Start button
            // begins the game.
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
        let window: Self = glib::Object::builder().property("application", app).build();

        // The Help menu's "How to Play" entry returns to the welcome
        // page from anywhere in the game.
        let how_to_play = gtk::gio::SimpleAction::new("how-to-play", None);
        let window_weak = window.downgrade();
        how_to_play.connect_activate(move |_, _| {
            if let Some(window) = window_weak.upgrade() {
                window.set_phase(Phase::Welcome);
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

    /// The current font scale (board width / design width). Used by the
    /// tests to observe the dynamic font sizing.
    #[doc(hidden)]
    pub fn font_scale(&self) -> f64 {
        self.widgets().font_scale()
    }
}
