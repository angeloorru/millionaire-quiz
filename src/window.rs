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
use crate::chain::Chain;

pub use crate::board_layout::BoardLayout;
pub use crate::game::{CORRECT_CLASSES, GameState, INCORRECT_CLASSES, Phase, time_limit};
pub use crate::questions::answer_letter;
pub use crate::settings::{Currency, Settings};
pub use crate::transitions::{
    ANSWER_ENTER_CLASSES, ANSWER_EXIT_CLASS, ANSWER_GLOW_CLASS, ANSWER_SHAKE_CLASS,
    QUESTION_ENTER_CLASSES, QUESTION_EXIT_CLASS,
};
pub(crate) use crate::widgets::settings_panel::SettingsPanel;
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
        /// The saved start-screen music preference, loaded from the
        /// settings file when the window is built. `None` means the
        /// user never picked one: the start screen plays the music.
        pub music_preference: Cell<Option<bool>>,
        /// The saved in-game music preference. `None` (never picked)
        /// keeps the game muted: the start screen's music ends when
        /// the game begins.
        pub game_music_preference: Cell<Option<bool>>,
        /// Whether the answer click, lifeline tap and button click
        /// preference is on.
        pub effects_enabled: Cell<bool>,
        /// The Settings panel, built on the first open.
        pub(crate) settings_panel: std::cell::OnceCell<SettingsPanel>,
        /// The window size the resized styles were last applied for.
        last_size: Cell<(i32, i32)>,
        /// The size the last allocation delivered, picked up by the
        /// frame clock's update phase (see `apply_pending_scale`).
        pending_size: Cell<(i32, i32)>,
        /// The frame-clock callback that applies the resized styles,
        /// registered while a resize is outstanding.
        scale_tick: RefCell<Option<gtk::TickCallbackId>>,
        /// The verdict chain's pending timer source (see `chain.rs`),
        /// canceled when a game is abandoned or restarted.
        pub chain: Chain,
        /// The entrance animation pair the next question takes: flipped
        /// on every entrance so the CSS animation-name changes and GTK
        /// restarts the animation even when the classes are re-applied
        /// within one style update (see game.rs).
        pub enter_variant: Cell<bool>,
        /// Whether the current question's entrance stagger is still
        /// running: answers lock only once it ends (see
        /// `transitions.rs`), so a click or an Enter on the focused
        /// first answer cannot lock an answer whose text has not
        /// appeared yet.
        pub entrance_open: Cell<bool>,
        /// The burger menu's Music toggle, created in `constructed()`.
        pub music_toggle: std::cell::OnceCell<gtk::gio::SimpleAction>,
        /// The burger menu's Effects toggle, created in `constructed()`.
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
            self.game_music_preference.set(settings.game_music);
            self.effects_enabled.set(settings.effects);
            let widgets = Widgets::build(&obj);
            // A saved mute is applied before the first play, so a
            // muted start never makes a sound. A never-picked
            // start-screen preference stays audible: the window opens
            // on the welcome screen, which plays it.
            if let Some(music) = settings.music {
                widgets.music.set_muted(!music);
            }
            widgets.set_effects_muted(!settings.effects);
            // The window opens on the welcome screen; the Start button
            // begins the game. The music starts right away.
            widgets.music.play();
            // constructed() runs exactly once per instance, so the
            // sets below cannot fail; a panic here would be pointless.
            self.widgets.set(widgets).ok();
            // On launch, keyboard focus lands on Start, the welcome
            // page's primary control. The grab only works once the
            // window is mapped, so it hooks the map signal; only the
            // welcome screen takes it, a mapped game board keeps its
            // first-answer focus.
            obj.connect_map(|window| {
                if window.state().borrow().phase() == Phase::Welcome {
                    let _ = window.widgets().btn_start.grab_focus();
                }
            });
            // The window actions live here too, so every construction
            // path gets them: a window built any way other than `new`
            // still behaves.
            obj.install_actions();
            self.music_toggle
                .set(super::MillionaireQuizWindow::add_sound_toggle(
                    &obj,
                    "toggle-music",
                    self.music_preference.get().unwrap_or(true),
                    super::MillionaireQuizWindow::set_music_enabled,
                ))
                .ok();
            self.effects_toggle
                .set(super::MillionaireQuizWindow::add_sound_toggle(
                    &obj,
                    "toggle-effects",
                    self.effects_enabled.get(),
                    super::MillionaireQuizWindow::set_effects_enabled,
                ))
                .ok();
        }
    }

    impl WidgetImpl for MillionaireQuizWindow {
        /// The natural size stays at the design size, so the window
        /// opens unscaled and the content's scaled measures cannot
        /// feed back into the window's size negotiation (that
        /// feedback made the window zoom in older builds). The
        /// minimum follows the content's actual minimum: the header
        /// bar over the visible page, which shrinks as the pages
        /// scale down with the window - so the window manager can
        /// never resize the window below what its content needs.
        fn measure(&self, orientation: gtk::Orientation, _for_size: i32) -> (i32, i32, i32, i32) {
            let design = if orientation == gtk::Orientation::Horizontal {
                1298
            } else {
                720
            };
            let minimum = self
                .widgets
                .get()
                .map(|widgets| widgets.content_minimum(orientation))
                .unwrap_or(0);
            // GTK's measure contract: the natural must be at least the
            // minimum. The natural stays the design size when the
            // content allows it; when the content (the wrapping rules
            // text at narrow widths) needs more, the natural follows.
            let natural = design.max(minimum);
            (minimum, natural, -1, -1)
        }

        /// The resized styles must not change inside the allocation
        /// pass: a style reload here invalidates the children's cached
        /// measures, so the frame paints the new styles in the old
        /// geometry - the flicker seen while the window is resized.
        /// The size is only recorded here; the frame clock's update
        /// phase applies the styles before the layout phase (see
        /// `apply_pending_scale`), so every frame paints styles and
        /// geometry computed together. Internal relayouts keep the
        /// window size and must not trigger a new update.
        fn size_allocate(&self, width: i32, height: i32, baseline: i32) {
            self.pending_size.set((width, height));
            self.parent_size_allocate(width, height, baseline);
            if self.pending_size.get() != self.last_size.get() && self.scale_tick.borrow().is_none()
            {
                let window = self.obj().downgrade();
                let tick = self
                    .obj()
                    .add_tick_callback(move |_, _| match window.upgrade() {
                        Some(window) => Self::apply_pending_scale(window.imp()),
                        None => glib::ControlFlow::Break,
                    });
                *self.scale_tick.borrow_mut() = Some(tick);
            }
        }
    }
    impl MillionaireQuizWindow {
        /// The frame-clock update callback for the resized styles: runs
        /// once per frame before the layout phase, applies the styles
        /// for the last allocated size and unregisters itself once the
        /// styles match the size, so the frame clock can idle between
        /// resizes.
        fn apply_pending_scale(&self) -> glib::ControlFlow {
            let pending = self.pending_size.get();
            if pending != self.last_size.get() {
                self.last_size.set(pending);
                if let Some(widgets) = self.widgets.get() {
                    widgets.update_font_scale(pending.0, pending.1);
                }
                return glib::ControlFlow::Continue;
            }
            // The pending size is applied: forget the callback
            // (returning Break unregisters it) so the frame clock can
            // stop ticking until the next resize.
            *self.scale_tick.borrow_mut() = None;
            glib::ControlFlow::Break
        }
    }
    impl WindowImpl for MillionaireQuizWindow {
        fn close_request(&self) -> glib::Propagation {
            // The scaled-font provider is registered display-wide: a
            // closed window must not keep its scale-specific CSS
            // affecting later windows (the tests build many). The
            // app's window close quits, so there is no reopen to
            // restyle.
            if let (Some(widgets), Some(display)) =
                (self.widgets.get(), gtk::gdk::Display::default())
            {
                gtk::style_context_remove_provider_for_display(&display, widgets.font_provider());
            }
            self.parent_close_request()
        }
    }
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
        glib::Object::builder().property("application", app).build()
    }

    /// Wire the window's Help menu actions. Called from
    /// `constructed()`, so every construction path gets them. The
    /// Music and Effects toggles are also built in `constructed()`
    /// (see `add_sound_toggle`): separate actions, so the background
    /// track and the click/tap sounds mute independently. The Music
    /// entry follows the current page (start screen or game), and
    /// both work on the welcome screen and while a game runs (see
    /// `set_phase`); on the end screens they are insensitive.
    fn install_actions(&self) {
        // The Help menu's "How to Play" entry shows the rules page.
        // Mid-game the running game is suspended and Continue brings
        // it back; see `game.rs::show_how_to_play`.
        let how_to_play = gtk::gio::SimpleAction::new("how-to-play", None);
        let window_weak = self.downgrade();
        how_to_play.connect_activate(move |_, _| {
            if let Some(window) = window_weak.upgrade() {
                window.show_how_to_play();
            }
        });
        self.add_action(&how_to_play);

        // The burger menu's "Project repository" entry opens the
        // repository in the default browser. Under Flatpak the URI
        // launch goes through the OpenURI portal, so it works
        // sandboxed.
        let repository = gtk::gio::SimpleAction::new("project-repository", None);
        let repository_weak = self.downgrade();
        repository.connect_activate(move |_, _| {
            if let Some(window) = repository_weak.upgrade() {
                let launcher = gtk::UriLauncher::new(REPOSITORY_URL);
                launcher.launch(Some(&window), gtk::gio::Cancellable::NONE, |_| {});
            }
        });
        self.add_action(&repository);

        // The burger menu's Settings panel opens on this action. The
        // sound toggles stay as window actions (the panel drives
        // them, the tests read them): the music one follows the
        // current page, the start screen's and the game's switches
        // are separate saved preferences (see `set_phase`).
        // The burger menu's Statistics entry shows the stats page
        // (see `game.rs::show_statistics`).
        let statistics = gtk::gio::SimpleAction::new("statistics", None);
        let statistics_weak = self.downgrade();
        statistics.connect_activate(move |_, _| {
            if let Some(window) = statistics_weak.upgrade() {
                window.show_statistics();
            }
        });
        self.add_action(&statistics);

        let settings_action = gtk::gio::SimpleAction::new("settings", None);
        let settings_weak = self.downgrade();
        settings_action.connect_activate(move |_, _| {
            if let Some(window) = settings_weak.upgrade() {
                window.open_settings_panel();
            }
        });
        self.add_action(&settings_action);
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

    /// Turn the background music on or off for the current page and
    /// persist that page's choice. The start screen's and the game's
    /// switches are separate saved preferences, so a page follows the
    /// user's pick from then on. A failed save only warns: the choice
    /// still applies for this run.
    pub(crate) fn set_music_enabled(&self, enabled: bool) {
        match self.state().borrow().phase() {
            Phase::Welcome => self.set_menu_music(enabled),
            Phase::Playing => self.set_game_music(enabled),
            // The entry is insensitive on the end screens.
            _ => {}
        }
    }

    /// Set the start screen's music preference. While the welcome
    /// screen is showing, the music follows right away.
    pub(crate) fn set_menu_music(&self, enabled: bool) {
        self.imp().music_preference.set(Some(enabled));
        if self.state().borrow().phase() == Phase::Welcome {
            self.widgets().music.set_muted(!enabled);
            self.music_toggle().set_state(&enabled.to_variant());
        }
        self.save_settings();
    }

    /// Set the in-game music preference. While a game runs, the
    /// music follows right away.
    pub(crate) fn set_game_music(&self, enabled: bool) {
        self.imp().game_music_preference.set(Some(enabled));
        if self.state().borrow().phase() == Phase::Playing {
            self.widgets().music.set_muted(!enabled);
            self.music_toggle().set_state(&enabled.to_variant());
        }
        self.save_settings();
    }

    /// The stats page's Clear button: confirm first, then reset. The
    /// dialog is built per click, like the questions file dialog.
    /// Public (doc-hidden) for the tests: the dialog's response
    /// cannot be driven headlessly, but building it must run.
    #[doc(hidden)]
    pub fn confirm_clear_statistics(&self) {
        crate::widgets::stats::confirm_clear(self);
    }

    /// Reset the statistics and refresh the stats page. Public
    /// (doc-hidden) for the tests: the confirm dialog cannot be
    /// driven headlessly.
    #[doc(hidden)]
    pub fn clear_statistics(&self) {
        crate::stats::reset();
        self.widgets().refresh_statistics();
    }

    /// Record a tiered answer's outcome directly, bypassing the
    /// verdict: the tests use this to pin the per-tier rows, which
    /// the verdict fills in the game itself. Public (doc-hidden) for
    /// the tests.
    #[doc(hidden)]
    pub fn record_tier_result(&self, tier: &str, correct: bool) {
        crate::stats::update(|stats| stats.tier_result(tier, correct));
    }

    /// The burger menu's Settings entry: present the sound switch
    /// panel, refreshed from the saved state. The game clock freezes
    /// while the panel is open, like the How to Play suspension.
    fn open_settings_panel(&self) {
        self.set_settings_open(true);
        let panel = self.settings_panel();
        panel
            .menu_music
            .set_active(self.music_preference().unwrap_or(true));
        panel
            .game_music
            .set_active(self.game_music_preference().unwrap_or(false));
        panel.effects.set_active(self.effects_enabled());
        panel.dialog.present(Some(self));
    }

    /// The Settings panel, built on first open: three switches
    /// driving the same saved preferences the menu used to carry.
    fn settings_panel(&self) -> &SettingsPanel {
        self.imp()
            .settings_panel
            .get_or_init(|| SettingsPanel::build(self))
    }

    /// The Settings panel's switches, for the tests: the dialog
    /// itself cannot be driven headlessly, but flipping a switch
    /// runs the same handler the user's click runs. Public
    /// (doc-hidden) for the tests.
    #[doc(hidden)]
    pub fn settings_switches(&self) -> (adw::SwitchRow, adw::SwitchRow, adw::SwitchRow) {
        let panel = self.settings_panel();
        (
            panel.menu_music.clone(),
            panel.game_music.clone(),
            panel.effects.clone(),
        )
    }

    /// Like `set_music_enabled`, for the answer click, the lifeline
    /// tap, the button clicks, the well-done applause (short and
    /// full), the lose trumpet, the time warning and the win cheer.
    pub(crate) fn set_effects_enabled(&self, enabled: bool) {
        self.imp().effects_enabled.set(enabled);
        self.widgets().set_effects_muted(!enabled);
        self.save_settings();
    }

    /// Persist the current preferences. A failure only warns: the
    /// choices still apply for this run.
    fn save_settings(&self) {
        let settings = Settings {
            currency: self.currency(),
            music: self.imp().music_preference.get(),
            game_music: self.imp().game_music_preference.get(),
            effects: self.imp().effects_enabled.get(),
        };
        if let Err(error) = settings.save() {
            glib::g_warning!(
                crate::APPLICATION_ID,
                "Could not save the settings: {error}"
            );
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
                let Some(window) = window.upgrade() else {
                    return;
                };
                // The pick is asynchronous; the read is too, so a
                // portal-backed or slow file cannot block the UI.
                // The validation, install and font checks are
                // in-memory and run once the read lands.
                let dialog_ref = dialog_ref.clone();
                let window = window.downgrade();
                file.load_contents_async(gtk::gio::Cancellable::NONE, move |result| {
                    let _keep_alive = &dialog_ref;
                    let Some(window) = window.upgrade() else {
                        return;
                    };
                    let outcome = Self::read_questions_result(result)
                        .and_then(|text| window.install_questions_text(&text));
                    window.show_import_outcome(&outcome);
                });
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
        let outcome =
            Self::read_questions_file(file).and_then(|text| self.install_questions_text(&text));
        self.show_import_outcome(&outcome);
        outcome
    }

    /// Validate, install and reload the bank from the file's `text`.
    /// Shared by the sync test path and the dialog's async read.
    fn install_questions_text(&self, text: &str) -> Result<usize, Vec<String>> {
        crate::questions::install_user_questions(text)
    }

    /// Show the import outcome in the welcome screen's feedback
    /// label: a green success line, an amber font warning, or the
    /// first two errors plus the count.
    fn show_import_outcome(&self, outcome: &Result<usize, Vec<String>>) {
        match outcome {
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
    }

    /// The read result as the file's UTF-8 text, shared by the sync
    /// test path and the dialog's async read.
    fn read_questions_result(
        result: Result<(glib::Slice<u8>, Option<glib::GString>), glib::Error>,
    ) -> Result<String, Vec<String>> {
        let (contents, _etag) =
            result.map_err(|error| vec![format!("could not read the questions file: {error}")])?;
        std::str::from_utf8(&contents)
            .map(str::to_owned)
            .map_err(|_| vec!["the questions file is not valid UTF-8".to_owned()])
    }

    /// The picked file's contents: read through gio (not a path), so
    /// Flatpak's document-portal files work.
    fn read_questions_file(file: &gtk::gio::File) -> Result<String, Vec<String>> {
        Self::read_questions_result(file.load_contents(gtk::gio::Cancellable::NONE))
    }

    /// The mutable game state (number of the current question, lock
    /// state). Used by the integration tests to inspect and set up
    /// game situations.
    #[doc(hidden)]
    pub fn state(&self) -> &RefCell<GameState> {
        &self.imp().state
    }

    /// The verdict chain's pending timer slot (see `chain.rs`).
    /// `pub(crate)`: used by the chain, not part of the public API.
    pub(crate) fn chain(&self) -> &Chain {
        &self.imp().chain
    }

    /// The entrance animation pair index (0 or 1) the next question
    /// takes, flipping the toggle for the one after. `pub(crate)`:
    /// used by the game flow in `game.rs`, not part of the public API.
    pub(crate) fn next_enter_variant(&self) -> usize {
        let variant = if self.imp().enter_variant.get() { 1 } else { 0 };
        self.imp().enter_variant.set(variant == 0);
        variant
    }

    /// Whether the current question's entrance stagger is still
    /// running: answers lock only once it ends. Public (doc-hidden)
    /// for the tests, which wait out the entrance before clicking.
    #[doc(hidden)]
    pub fn entrance_open(&self) -> bool {
        self.imp().entrance_open.get()
    }

    /// Set the entrance stagger state (see `entrance_open`).
    /// `pub(crate)`: driven by `transitions.rs`, not part of the
    /// public API.
    pub(crate) fn set_entrance_open(&self, open: bool) {
        self.imp().entrance_open.set(open);
    }

    /// The burger menu's Music toggle action.
    #[doc(hidden)]
    pub fn music_toggle(&self) -> &gtk::gio::SimpleAction {
        self.imp()
            .music_toggle
            .get()
            .expect("the music toggle is created in constructed()")
    }

    /// The burger menu's Effects toggle action.
    #[doc(hidden)]
    pub fn effects_toggle(&self) -> &gtk::gio::SimpleAction {
        self.imp()
            .effects_toggle
            .get()
            .expect("the effects toggle is created in constructed()")
    }

    /// The saved start-screen music preference: `None` until the user
    /// picks one. Public (doc-hidden) for the tests.
    #[doc(hidden)]
    pub fn music_preference(&self) -> Option<bool> {
        self.imp().music_preference.get()
    }

    /// The saved in-game music preference: `None` until the user
    /// picks one. Public (doc-hidden) for the tests.
    #[doc(hidden)]
    pub fn game_music_preference(&self) -> Option<bool> {
        self.imp().game_music_preference.get()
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
