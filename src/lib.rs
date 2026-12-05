//! Who Wants To Be a Millionaire — a quiz game for GTK.
//!
//! This crate is the game library, used by the `who-wants-to-be-a-millionaire` binary and
//! by the integration tests in `tests/`.

mod board_layout;
mod game;
pub mod questions;
mod sound;
mod widgets;
pub mod window;

use adw::prelude::*;
use gtk::gio;
use gtk::glib;
use window::WhoWantsToBeAMillionaireWindow;

pub(crate) const APPLICATION_ID: &str = "io.github.angeloorru.whoWantsToBeAMillionaire";

/// The GResource path prefix of the assets compiled in by `build.rs`;
/// must match `data/resources.gresource.xml`.
#[doc(hidden)]
pub const RESOURCE_BASE: &str = "/io/github/angeloorru/whoWantsToBeAMillionaire";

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
                .application_name("Who Wants To Be a Millionaire")
                .application_icon("whoWantsToBeAMillionaire")
                .version(env!("CARGO_PKG_VERSION"))
                .license_type(gtk::License::Gpl20)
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
pub fn activate(app: &adw::Application) -> WhoWantsToBeAMillionaireWindow {
    // The game always runs with the dark color scheme.
    adw::StyleManager::default().set_color_scheme(adw::ColorScheme::ForceDark);

    load_stylesheet();

    WhoWantsToBeAMillionaireWindow::new(app)
}

/// Register the stylesheet and images compiled into the binary by
/// `build.rs`.
///
/// The tests build windows directly instead of going through
/// `activate`, so both entry points call this. `Once` registers the
/// bundle at most once per process.
pub(crate) fn ensure_resources_registered() {
    static REGISTERED: std::sync::Once = std::sync::Once::new();

    REGISTERED.call_once(|| {
        gio::resources_register_include!("resources.gresource")
            .expect("could not register the embedded resources");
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
        gtk::STYLE_PROVIDER_PRIORITY_USER,
    );
}
