//! Millionaire Quiz - a quiz game for GTK.
//!
//! This crate is the game library, used by the `millionaire-quiz` binary and
//! by the integration tests in `tests/`.

mod board_layout;
mod chain;
mod game;
pub mod questions;
mod settings;
mod sound;
mod stats;
pub mod timer;
mod transitions;
mod widgets;
pub mod window;

use adw::prelude::*;
use gtk::gio;
use gtk::glib;
use window::MillionaireQuizWindow;

pub(crate) const APPLICATION_ID: &str = "io.github.angeloorru.millionaire-quiz";

/// The project's repository, linked from the burger menu and the
/// About dialog.
pub(crate) const REPOSITORY_URL: &str = "https://github.com/angeloorru/millionaire-quiz";

/// The contact address shown in the About dialog.
pub(crate) const CONTACT_EMAIL: &str = "angelo.orru@ao-squared.co.uk";

/// The GResource path prefix of the assets compiled in by `build.rs`;
/// must match `data/resources.gresource.xml`.
#[doc(hidden)]
pub const RESOURCE_BASE: &str = "/io/github/angeloorru/millionaire-quiz";

/// Whether the tests asked for short verdict-chain delays (see
/// `set_fast_test`). Off by default, so the app and the tests that
/// pin the real durations keep them.
fn fast_test() -> bool {
    FAST_TEST.load(std::sync::atomic::Ordering::Relaxed)
}

/// Shrink every verdict-chain delay to 10ms: the test suite turns
/// this on, so scenarios that only need the game to advance do not
/// wait out the real 1500ms/2200ms/1000ms chain. The chain itself
/// stays real (a timeout source on the main context, in the same
/// order); only the durations change. Scenarios that pin the real
/// durations switch the flag off for their run. Public (doc-hidden)
/// for the tests.
#[doc(hidden)]
pub fn set_fast_test(fast: bool) {
    FAST_TEST.store(fast, std::sync::atomic::Ordering::Relaxed);
}

/// The shared fast-test switch. Process-wide, like the rest of the
/// test knobs; the tests drive it from one thread.
static FAST_TEST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Run the game application. GTK picks the Wayland backend
/// automatically when running in a Wayland session.
pub fn run() -> glib::ExitCode {
    build_app().run()
}

/// Build the game's application with its actions wired up.
pub fn build_app() -> adw::Application {
    build_app_with_id(APPLICATION_ID)
}

/// Build the application for `application_id`. Separate from
/// `build_app` so tests can register the app without colliding with a
/// running instance of the game.
#[doc(hidden)]
pub fn build_app_with_id(application_id: &str) -> adw::Application {
    let app = adw::Application::builder()
        .application_id(application_id)
        .build();

    // Ctrl+Q quits.
    let quit_action = gtk::gio::SimpleAction::new("quit", None);
    quit_action.connect_activate(glib::clone!(
        #[weak]
        app,
        move |_, _| {
            app.quit();
        }
    ));
    app.add_action(&quit_action);
    app.set_accels_for_action("app.quit", &["<primary>q"]);

    // The Help menu's About entry.
    let about_action = gtk::gio::SimpleAction::new("about", None);
    about_action.connect_activate(glib::clone!(
        #[weak]
        app,
        move |_, _| {
            let about = adw::AboutDialog::builder()
                .application_name("Millionaire Quiz")
                .application_icon(APPLICATION_ID)
                .version(env!("CARGO_PKG_VERSION"))
                .license_type(gtk::License::Gpl20)
                .website(REPOSITORY_URL)
                .copyright(format!("© 2026 Angelo Orru · {CONTACT_EMAIL}"))
                .developers(vec!["Angelo Orru"])
                .build();
            about.present(app.active_window().as_ref());
        }
    ));
    app.add_action(&about_action);

    app.connect_activate(|app| {
        activate(app).present();
    });

    app
}

/// Apply the app-wide look (dark color scheme, stylesheet) and build
/// the game window. The caller decides when to show the window.
pub fn activate(app: &adw::Application) -> MillionaireQuizWindow {
    // The game always runs with the dark color scheme.
    adw::StyleManager::default().set_color_scheme(adw::ColorScheme::ForceDark);

    load_stylesheet();

    MillionaireQuizWindow::new(app)
}

/// Register the GResource bundle compiled in by `build.rs`. Needs no
/// display, so both the app and the headless questions tests can call
/// it. `Once` registers the bundle at most once per process.
pub(crate) fn register_resources() {
    static REGISTERED: std::sync::Once = std::sync::Once::new();

    REGISTERED.call_once(|| {
        gio::resources_register_include!("resources.gresource")
            .expect("could not register the embedded resources");
    });
}

/// Register the stylesheet and images compiled into the binary by
/// `build.rs`, and resolve the application id to the bundled logo.
///
/// The tests build windows directly instead of going through
/// `activate`, so both entry points call this.
pub(crate) fn ensure_resources_registered() {
    register_resources();

    // Resolve the application id as an icon name (window icon, About
    // dialog) to the bundled logo: look unthemed icons up in the
    // bundle's img/ directory.
    static ICON_PATH_REGISTERED: std::sync::Once = std::sync::Once::new();
    ICON_PATH_REGISTERED.call_once(|| {
        gtk::IconTheme::for_display(
            &gtk::gdk::Display::default().expect("could not connect to a display"),
        )
        .add_resource_path(&format!("{RESOURCE_BASE}/img"));
    });
}

/// Quiet GTK's transient "Trying to measure" warnings. The board's
/// scaled styles refresh when the window size changes, but the widget
/// size caches can lag one frame behind a resize (notably when
/// unmaximizing), so GTK warns about a measurement it redoes correctly
/// right after. The warning is benign - drop only it and let any other
/// warning through.
///
/// Both the app and the tests build windows, so both go through
/// `Widgets::build`, which calls this. `Once` installs the writer at
/// most once per process.
pub(crate) fn quiet_transient_measure_warnings() {
    static QUIETED: std::sync::Once = std::sync::Once::new();

    QUIETED.call_once(|| {
        glib::log_set_writer_func(|level, fields| {
            let measuring = fields
                .iter()
                .find(|field| field.key() == "MESSAGE")
                .and_then(|field| field.value_str())
                .is_some_and(|message| message.contains("Trying to measure"));
            if level == glib::LogLevel::Warning && measuring {
                return glib::LogWriterOutput::Handled;
            }
            glib::log_writer_default(level, fields)
        });
    });
}

fn load_stylesheet() {
    ensure_resources_registered();

    // The stylesheet's `url("img/...")` references resolve relative to
    // the stylesheet's resource path.
    let provider = gtk::CssProvider::new();
    provider.load_from_resource(&format!("{RESOURCE_BASE}/style.css"));

    gtk::style_context_add_provider_for_display(
        &gtk::gdk::Display::default().expect("could not connect to a display"),
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}
