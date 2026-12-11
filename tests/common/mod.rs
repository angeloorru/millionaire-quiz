//! Shared helpers for the integration tests.
//!
//! Each test file is its own crate; this module is compiled into every
//! binary that declares `mod common`, so not every helper is used by
//! every binary.

#![allow(dead_code)]

use gtk::prelude::*;
use std::path::{Path, PathBuf};

/// The application id the tests build windows under: the app's id with
/// a `.test` suffix, so the test app never collides with a running
/// game.
pub const TEST_APPLICATION_ID: &str = "io.github.angeloorru.millionaire-quiz.test";

/// The app's id, the XDG subdirectory the game reads and writes.
pub const APPLICATION_ID: &str = "io.github.angeloorru.millionaire-quiz";

/// A registered test application: startup is emitted so windows can
/// be added without a warning. Every GTK test binary opens its
/// scenarios with this.
pub fn test_app() -> adw::Application {
    let app = adw::Application::builder()
        .application_id(TEST_APPLICATION_ID)
        .build();
    let _ = app.register(gtk::gio::Cancellable::NONE);
    app
}

/// Set an environment variable for the whole test run. Edition 2024
/// marks `std::env::set_var` unsafe (it is not thread-safe), but the
/// tests only call this from the `Once` in their `init`, before GTK or
/// any other thread starts.
pub fn set_test_env<K: AsRef<std::ffi::OsStr>, V: AsRef<std::ffi::OsStr>>(name: K, value: V) {
    // SAFETY: only called from `INIT.call_once` (see the callers'
    // `init`), so no other thread has been created yet.
    unsafe { std::env::set_var(name, value) }
}

/// Mute the sounds for the test run: the streams still play, at zero
/// volume. A run that sets `MILLIONAIRE_QUIZ_TEST_AUDIO` keeps the
/// sound on instead, so the audio-behaviour assertions can execute on
/// a machine with audio; CI never sets the variable and stays silent.
pub fn mute_sounds() {
    if std::env::var_os("MILLIONAIRE_QUIZ_TEST_AUDIO").is_none() {
        set_test_env("MILLIONAIRE_QUIZ_SILENT", "1");
    }
}

/// Initialize GTK and Adwaita, once per process.
pub fn init_gtk() {
    gtk::init().expect("failed to initialize GTK");
    adw::init().expect("failed to initialize Adwaita");
}

/// The settings file the game reads: `$XDG_CONFIG_HOME/<app id>/settings.toml`.
pub fn settings_path() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .expect("init sets XDG_CONFIG_HOME")
        .join(APPLICATION_ID)
        .join("settings.toml")
}

/// A unique scratch path in the temp dir, so parallel tests never
/// collide.
pub fn temp_file(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("millionaire-quiz-{}-{name}", std::process::id()))
}

/// A PID-scoped scratch root for the XDG dirs, removed on drop so a
/// failing test leaves no stale files for the next run.
pub struct ScratchDir(PathBuf);

impl ScratchDir {
    pub fn new(name: &str) -> Self {
        Self(std::env::temp_dir().join(format!("millionaire-quiz-{name}-{}", std::process::id())))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    /// The app's data dir inside the scratch root.
    pub fn data_dir(&self) -> PathBuf {
        self.0.join("data").join(APPLICATION_ID)
    }

    /// The app's config dir inside the scratch root.
    pub fn config_dir(&self) -> PathBuf {
        self.0.join("config").join(APPLICATION_ID)
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
