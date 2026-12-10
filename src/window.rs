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

use crate::REPOSITORY_URL;

pub use crate::board_layout::BoardLayout;
pub use crate::game::{CORRECT_CLASSES, GameState, INCORRECT_CLASSES, Phase, time_limit};
pub use crate::questions::answer_letter;
pub use crate::settings::{Currency, Settings};
pub use crate::widgets::{Confetti, FeedbackKind, Widgets};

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
        /// The saved music preference, loaded from the settings file
        /// when the window is built. `None` means the user never
        /// picked one: the welcome screen plays the music, the game
        /// mutes it (see `game.rs::set_phase`).
        pub music_preference: Cell<Option<bool>>,
        /// Whether the answer click, lifeline tap and button click
        /// preference is on.
        pub effects_enabled: Cell<bool>,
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
            // The saved preferences drive the welcome screen and the
            // sounds from the moment the window is built.
            let settings = Settings::load();
            self.currency.set(settings.currency);
            self.music_preference.set(settings.music);
            self.effects_enabled.set(settings.effects);
            let widgets = Widgets::build(&obj);
            // A saved mute is applied before the first play, so a
            // muted start never makes a sound. A never-picked music
            // preference stays audible: the window opens on the
            // welcome screen, which plays it.
            if let Some(music) = settings.music {
                widgets.music.set_muted(!music);
            }
            if !settings.effects {
                widgets.answer_sound.set_muted(true);
                widgets.lifeline_sound.set_muted(true);
                widgets.click_sound.set_muted(true);
                widgets.well_done_sound.set_muted(true);
                widgets.win_sound.set_muted(true);
                widgets.wrong_answer_sound.set_muted(true);
                widgets.timeout_warning_sound.set_muted(true);
            }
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
        /// feed back into the window's size negotiation - that would
        /// make the window resize itself whenever the fonts are
        /// rescaled or the question changes, zooming forever.
        ///
        /// The minimum is much smaller than the design size, though: a
        /// window manager clamps a side snap to the minimum, and a
        /// minimum at the design width makes a right snap keep the
        /// design width while anchoring the window's left edge at the
        /// half-monitor mark - pushing the window's right edge (and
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
            if self.last_size.replace((width, height)) != (width, height)
                && let Some(widgets) = self.widgets.get()
            {
                widgets.update_font_scale(width, height);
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
        @implements gtk::Accessible, gtk::gio::ActionGroup, gtk::gio::ActionMap,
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

        // The burger menu's "Project repository" entry opens the
        // repository in the default browser. Under Flatpak the URI
        // launch goes through the OpenURI portal, so it works
        // sandboxed.
        let repository = gtk::gio::SimpleAction::new("project-repository", None);
        let repository_weak = window.downgrade();
        repository.connect_activate(move |_, _| {
            if let Some(window) = repository_weak.upgrade() {
                let launcher = gtk::UriLauncher::new(REPOSITORY_URL);
                launcher.launch(Some(&window), gtk::gio::Cancellable::NONE, |_| {});
            }
        });
        window.add_action(&repository);

        // The burger menu's Music and Effects toggles: separate, so
        // the background track and the click/tap sounds mute
        // independently. The check items start from the saved
        // preference, and both entries work on the welcome screen and
        // while a game runs (see `set_phase`); on the end screens
        // they are insensitive.
        let toggle_music = Self::add_sound_toggle(
            &window,
            "toggle-music",
            window.music_preference().unwrap_or(true),
            Self::set_music_enabled,
        );
        let toggle_effects = Self::add_sound_toggle(
            &window,
            "toggle-effects",
            window.effects_enabled(),
            Self::set_effects_enabled,
        );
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
    /// `initial` is the saved preference, so the check item matches
    /// it from the start, and `apply` receives the window and the
    /// requested state. Whether the entry is sensitive is `set_phase`'s
    /// job: the window opens on the welcome screen, which never goes
    /// through `set_phase`, so a creation-time disable would leave the
    /// entries dead on first launch.
    fn add_sound_toggle(
        window: &Self,
        name: &'static str,
        initial: bool,
        apply: impl Fn(&Self, bool) + 'static,
    ) -> gtk::gio::SimpleAction {
        let action = gtk::gio::SimpleAction::new_stateful(name, None, &initial.to_variant());
        let window_weak = window.downgrade();
        action.connect_change_state(move |action, value| {
            let enabled = value.and_then(|value| value.get::<bool>()).unwrap_or(true);
            action.set_state(&enabled.to_variant());
            if let Some(window) = window_weak.upgrade() {
                apply(&window, enabled);
            }
        });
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
    /// persist the choice. The whole settings struct is saved, so the
    /// sound switches are preserved. A failed save only warns: the
    /// choice still applies for this run.
    pub(crate) fn select_currency(&self, currency: Currency) {
        if self.currency() == currency {
            return;
        }
        self.imp().currency.set(currency);
        self.widgets().set_currency(currency);
        self.save_settings();
    }

    /// Turn the background music on or off and persist the choice.
    /// Picking a preference ends the welcome-only default: the saved
    /// choice governs both pages from then on. A failed save only
    /// warns: the choice still applies for this run.
    pub(crate) fn set_music_enabled(&self, enabled: bool) {
        self.imp().music_preference.set(Some(enabled));
        self.widgets().music.set_muted(!enabled);
        self.save_settings();
    }

    /// Like `set_music_enabled`, for the answer click, the lifeline
    /// tap, the button clicks, the well-done applause, the lose
    /// trumpet, the time warning and the win cheer.
    pub(crate) fn set_effects_enabled(&self, enabled: bool) {
        self.imp().effects_enabled.set(enabled);
        self.widgets().answer_sound.set_muted(!enabled);
        self.widgets().lifeline_sound.set_muted(!enabled);
        self.widgets().click_sound.set_muted(!enabled);
        self.widgets().well_done_sound.set_muted(!enabled);
        self.widgets().win_sound.set_muted(!enabled);
        self.widgets().wrong_answer_sound.set_muted(!enabled);
        self.widgets().timeout_warning_sound.set_muted(!enabled);
        self.save_settings();
    }

    /// Persist the current preferences. A failure only warns: the
    /// choices still apply for this run.
    fn save_settings(&self) {
        let settings = Settings {
            currency: self.currency(),
            music: self.imp().music_preference.get(),
            effects: self.imp().effects_enabled.get(),
        };
        if let Err(error) = settings.save() {
            eprintln!("Could not save the settings: {error}");
        }
    }

    /// The start screen's "Questions file…" button: open a GTK file
    /// dialog and import the picked TOML. Cancelling does nothing.
    /// Under Flatpak the dialog goes through the XDG document portal,
    /// so the pick works without any filesystem permissions.
    pub(crate) fn select_questions_file(&self) {
        let dialog = Self::questions_file_dialog();
        let window = self.downgrade();
        // Keep the dialog alive until the asynchronous pick finishes.
        let dialog_ref = dialog.clone();
        dialog.open(
            Some(self),
            gtk::gio::Cancellable::NONE,
            move |result: Result<gtk::gio::File, glib::Error>| {
                let _keep_alive = &dialog_ref;
                let Ok(file) = result else { return };
                if let Some(window) = window.upgrade() {
                    // The outcome is shown in the feedback label.
                    let _ = window.import_questions_file(&file);
                }
            },
        );
    }

    /// The file dialog for a custom questions file: `*.toml` only.
    fn questions_file_dialog() -> gtk::FileDialog {
        let dialog = gtk::FileDialog::new();
        dialog.set_title("Questions file");
        dialog.set_accept_label(Some("Import"));
        let filter = gtk::FileFilter::new();
        filter.set_name(Some("TOML questions files"));
        filter.add_pattern("*.toml");
        let filters = gtk::gio::ListStore::new::<gtk::FileFilter>();
        filters.append(&filter);
        dialog.set_filters(Some(&filters));
        dialog.set_default_filter(Some(&filter));
        dialog
    }

    /// Read, validate, install and report the picked file. Returns the
    /// imported count or the errors; the feedback label shows the
    /// outcome either way. Public (doc-hidden) for the tests: the
    /// dialog itself cannot be driven headlessly.
    #[doc(hidden)]
    pub fn import_questions_file(&self, file: &gtk::gio::File) -> Result<usize, Vec<String>> {
        let outcome = Self::read_questions_file(file)
            .and_then(|text| crate::questions::install_user_questions(&text));
        match &outcome {
            Ok(count) => {
                // The file is installed and playing, but the board can
                // only draw the characters this system has fonts for:
                // warn about the scripts that would show as empty
                // boxes instead of silently importing a broken file.
                let missing = crate::questions::missing_font_scripts(
                    &self.pango_context(),
                    &crate::questions::questions(),
                );
                if missing.is_empty() {
                    self.widgets().show_feedback(
                        &format!("Custom questions loaded: {count} questions."),
                        FeedbackKind::Success,
                    );
                } else {
                    self.widgets().show_feedback(
                        &format!(
                            "Custom questions loaded: {count} questions.\n\
                             This system has no fonts for {}, so those \
                             characters may show as empty boxes.",
                            missing.join(", ")
                        ),
                        FeedbackKind::Warning,
                    );
                }
            }
            Err(errors) => {
                let mut text = errors
                    .iter()
                    .take(2)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join("\n");
                if errors.len() > 2 {
                    text.push_str(&format!("\nand {} more", errors.len() - 2));
                }
                self.widgets().show_feedback(&text, FeedbackKind::Error);
            }
        }
        outcome
    }

    /// The picked file's contents: read through gio (not a path), so
    /// Flatpak's document-portal files work.
    fn read_questions_file(file: &gtk::gio::File) -> Result<String, Vec<String>> {
        let (contents, _etag) = file
            .load_contents(gtk::gio::Cancellable::NONE)
            .map_err(|error| vec![format!("could not read the questions file: {error}")])?;
        std::str::from_utf8(&contents)
            .map(str::to_owned)
            .map_err(|_| vec!["the questions file is not valid UTF-8".to_owned()])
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

    /// The saved music preference: `None` until the user picks one in
    /// the menu. Public (doc-hidden) for the tests.
    #[doc(hidden)]
    pub fn music_preference(&self) -> Option<bool> {
        self.imp().music_preference.get()
    }

    /// Whether the saved effects preference is on. Public (doc-hidden)
    /// for the tests.
    #[doc(hidden)]
    pub fn effects_enabled(&self) -> bool {
        self.imp().effects_enabled.get()
    }

    /// The current font scale (board width / design width). Used by the
    /// tests to observe the dynamic font sizing.
    #[doc(hidden)]
    pub fn font_scale(&self) -> f64 {
        self.widgets().font_scale()
    }
}
