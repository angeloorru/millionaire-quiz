//! Who Wants To Be a Millionaire — a quiz game for GTK.
//!
//! This crate is the game library, used by the `who-wants-to-be-a-millionaire` binary and
//! by the integration tests in `tests/`.

pub mod questions;
pub mod window;

use gtk::glib;
use gtk::prelude::*;
use window::WhoWantsToBeAMillionaireWindow;

const APPLICATION_ID: &str = "io.github.angeloorru.whoWantsToBeAMillionaire";
const CSS_PATH: &str = "data/resources/style.css";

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

fn load_stylesheet() {
    // The stylesheet's `url("img/...")` references resolve relative to
    // the stylesheet itself.
    let provider = gtk::CssProvider::new();
    if std::path::Path::new(CSS_PATH).exists() {
        provider.load_from_path(CSS_PATH);
    } else {
        eprintln!("Stylesheet not found at {CSS_PATH}; run from the repository root");
    }

    gtk::style_context_add_provider_for_display(
        &gtk::gdk::Display::default().expect("could not connect to a display"),
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_USER,
    );
}
