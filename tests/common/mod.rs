//! Shared helpers for the integration tests.
//!
//! Each test file is its own crate; this module is compiled into every
//! binary that declares `mod common`, so not every helper is used by
//! every binary.

#![allow(dead_code)]

use gtk::prelude::*;
use millionaire_quiz::window::{
    ANSWER_ENTER_CLASSES, MillionaireQuizWindow, Phase, QUESTION_ENTER_CLASSES, Widgets,
};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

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
/// The settings for the bulk of the scenarios: the assertions pin the
/// canonical £ texts, so the display currency must stay GBP.
pub const GBP_SETTINGS: &str = "currency = \"GBP\"\n";
// The failed scenarios, collected by `run_scenario` and reported by
// the single assertion at the end of each binary's scenario test. The
// scenarios run on one thread, so a `RefCell` behind a thread-local
// is enough.
thread_local! {
    pub static SCENARIO_FAILURES: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

// The gtk-enable-animations value from before the first flip,
// recorded by `set_animations` and restored by `run_scenario` when a
// scenario panics. Thread-local like the failures: one test thread.
thread_local! {
    static PREVIOUS_ANIMATIONS: std::cell::RefCell<Option<bool>> = const { std::cell::RefCell::new(None) };
}
/// Write the currency settings file the next window will load.
pub fn write_settings(contents: &str) {
    let path = settings_path();
    std::fs::create_dir_all(path.parent().expect("the settings file has a parent"))
        .expect("could not create the scratch config dir");
    std::fs::write(&path, contents).expect("could not write the settings file");
}
/// Remove the currency settings file, leaving the default currency.
pub fn remove_settings() {
    std::fs::remove_file(settings_path()).ok();
}
/// Set up the scratch XDG dirs and GTK. The returned guard removes
/// the scratch dir on drop, so even a failing run leaves nothing
/// behind.
pub fn init(name: &str) -> ScratchDir {
    static INIT: std::sync::Once = std::sync::Once::new();
    let root = ScratchDir::new(name);
    INIT.call_once(|| {
        // Drop the fixed scratch dirs older versions of this file
        // used: they were shared between runs, and stale files in
        // them silently changed the question bank.
        let _ = std::fs::remove_dir_all(std::env::temp_dir().join("millionaire-quiz-test-data"));
        let _ = std::fs::remove_dir_all(std::env::temp_dir().join("millionaire-quiz-test-config"));
        // Point the user data dir at a scratch dir so the tests never
        // pick up a real user's questions file.
        set_test_env("XDG_DATA_HOME", root.path().join("data"));
        // Same for the config dir: the tests read and write the
        // currency settings, and GTK reads its own settings.ini there.
        set_test_env("XDG_CONFIG_HOME", root.path().join("config"));
        // The tests play the game's sounds; mute them so a test run is
        // silent. The streams still play, only at zero volume.
        mute_sounds();
        // Most scenarios only need the game to advance, so the verdict
        // chain runs at 10ms a step. The scenarios that pin the real
        // durations switch the flag off for their run.
        millionaire_quiz::set_fast_test(true);
        init_gtk();
        // The transient "Trying to measure" warnings are filtered by the
        // library (`quiet_transient_measure_warnings`), installed on the
        // first window build.
        write_settings(GBP_SETTINGS);
    });
    root
}
/// A panic payload as its message, when the payload carries one.
/// The payload must arrive by value: `Box<dyn Any + Send>` forwards
/// its `Any` impl to the boxed value, while a reference to the box
/// downcasts as the box itself and loses the message.
pub fn panic_message(payload: Box<dyn std::any::Any + Send>) -> String {
    if let Some(message) = payload.downcast_ref::<&str>() {
        (*message).to_owned()
    } else if let Some(message) = payload.downcast_ref::<String>() {
        message.clone()
    } else {
        "the scenario panicked without a message".to_owned()
    }
}
/// Run one scenario, printing its name first: the whole suite is a
/// single test, so without this a stalled scenario is invisible in the
/// CI logs (libtest only names the test). The CI test steps run with
/// `--nocapture` so these lines stream into the log.
///
/// A failing scenario is caught and recorded, and the shared state it
/// may have left dirty (the settings file, the fast-test flag) is
/// restored, so the later scenarios still run against known state. The
/// failures panic once at the end of the suite, after every scenario
/// has run.
pub fn run_scenario(app: &adw::Application, name: &str, scenario: impl FnOnce(&adw::Application)) {
    println!("scenario: {name}");
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| scenario(app)));
    if let Err(payload) = outcome {
        write_settings(GBP_SETTINGS);
        millionaire_quiz::set_fast_test(true);
        // The animation scenarios flip gtk-enable-animations; restore
        // the value from before the first flip (recorded by
        // `set_animations`) so a failed run cannot leak reduced motion
        // into the later scenarios.
        let previous = PREVIOUS_ANIMATIONS.with(|previous| previous.borrow().unwrap_or(true));
        if let Some(settings) = gtk::Settings::default() {
            settings.set_gtk_enable_animations(previous);
        }
        SCENARIO_FAILURES.with(|failures| {
            failures
                .borrow_mut()
                .push(format!("{name}: {}", panic_message(payload)));
        });
    }
}
/// Whether the test run is silent (`MILLIONAIRE_QUIZ_SILENT`, set by
/// `init` through `common::mute_sounds` unless the run asked for
/// audio with `MILLIONAIRE_QUIZ_TEST_AUDIO`). In a silent run
/// `Sound::play` never builds a GStreamer pipeline, so playback state
/// cannot be observed - the mute flags are the observable state there.
pub fn silent_run() -> bool {
    std::env::var_os("MILLIONAIRE_QUIZ_SILENT").is_some()
}
/// Build a window and press Start, so the game is playing question 1.
pub fn started_game(app: &adw::Application) -> MillionaireQuizWindow {
    let window = MillionaireQuizWindow::new(app);
    assert_eq!(
        window.state().borrow().phase(),
        Phase::Welcome,
        "a new window should show the welcome screen"
    );
    window.widgets().btn_start.emit_clicked();
    assert_eq!(
        window.state().borrow().phase(),
        Phase::Playing,
        "Start did not begin the game"
    );
    window
}
/// Pump the main context until `condition` holds or the deadline
/// passes. Used to let the real 1500ms/1000ms game timers fire. A
/// periodic wakeup source keeps the blocking iteration bounded, so
/// the wait sleeps between events instead of busy-spinning a core.
pub fn wait_until(deadline: Instant, condition: impl Fn() -> bool) -> bool {
    let wakeup = gtk::glib::timeout_add_local(Duration::from_millis(5), || {
        gtk::glib::ControlFlow::Continue
    });
    while Instant::now() < deadline && !condition() {
        gtk::glib::MainContext::default().iteration(true);
    }
    wakeup.remove();
    condition()
}
/// The desktop GTK settings, used by the animation scenarios to flip
/// `gtk-enable-animations` (the GNOME "Reduce Animation" toggle).
pub fn gtk_settings() -> gtk::Settings {
    gtk::Settings::default().expect("GTK settings must exist in the test display")
}
/// Flip `gtk-enable-animations` and wait for the property to take
/// effect: GTK settings can notify asynchronously, so the scenarios
/// poll instead of assuming the setter is synchronous. The value from
/// before the first flip is recorded, so `run_scenario` can restore
/// it after a panic.
pub fn set_animations(settings: &gtk::Settings, enabled: bool) {
    PREVIOUS_ANIMATIONS
        .with(|previous| *previous.borrow_mut() = Some(settings.is_gtk_enable_animations()));
    settings.set_gtk_enable_animations(enabled);
    assert!(
        wait_until(Instant::now() + Duration::from_secs(1), || {
            settings.is_gtk_enable_animations() == enabled
        }),
        "gtk-enable-animations did not take effect"
    );
}
/// The entrance animation variant (0 or 1) on the question label,
/// asserting the four answer buttons wear the matching pair. Panics
/// when the label wears no or both entrance classes.
pub fn enter_variant(window: &MillionaireQuizWindow) -> usize {
    let widgets = window.widgets();
    let label = &widgets.lbl_question;
    let variant = match (
        label.has_css_class(QUESTION_ENTER_CLASSES[0]),
        label.has_css_class(QUESTION_ENTER_CLASSES[1]),
    ) {
        (true, false) => 0,
        (false, true) => 1,
        _ => panic!("the question label wears no or both entrance classes"),
    };
    for (index, button) in widgets.answer_buttons.iter().enumerate() {
        assert!(
            button.has_css_class(ANSWER_ENTER_CLASSES[variant]),
            "answer button {index} does not wear the matching entrance class"
        );
        assert!(
            !button.has_css_class(ANSWER_ENTER_CLASSES[1 - variant]),
            "answer button {index} wears the other entrance class too"
        );
    }
    variant
}
/// The stream must reach the playing state within a short pump: the
/// media backend can lag behind the `play` call on a cold start, so
/// the check waits briefly instead of reading the state once.
pub fn expect_playing(sound: &gtk::MediaFile, what: &str) {
    assert!(
        wait_until(Instant::now() + Duration::from_secs(2), || sound
            .is_playing()),
        "{what}"
    );
}
/// Whether the presented window's frame clock is advancing the
/// countdown: a compositor keeps an occluded window's frame clock
/// throttled (no frame callbacks), so the clock never ticks and the
/// time-dependent checks cannot run. Probe for `probe`: when the
/// remaining time has not dropped by a third of the probe, the clock
/// is stalled (or too throttled for the later waits) and the caller
/// prints a note and skips its on-screen checks.
pub fn frame_clock_ticks(window: &MillionaireQuizWindow, probe: Duration) -> bool {
    let timer = &window.widgets().timer;
    let start = timer.remaining().expect("the clock is running");
    let threshold = probe / 3;
    wait_until(Instant::now() + probe, || {
        timer
            .remaining()
            .is_some_and(|remaining| start.saturating_sub(remaining) >= threshold)
    })
}
/// The stats file the game writes: `$XDG_DATA_HOME/<application id>/stats.toml`.
pub fn stats_path() -> std::path::PathBuf {
    std::env::var_os("XDG_DATA_HOME")
        .map(std::path::PathBuf::from)
        .expect("init sets XDG_DATA_HOME")
        .join("io.github.angeloorru.millionaire-quiz")
        .join("stats.toml")
}
/// Open the statistics page through the burger menu action.
pub fn open_statistics(window: &MillionaireQuizWindow) {
    let _ = gtk::prelude::WidgetExt::activate_action(window, "win.statistics", None);
}
/// The scale the board's layout manager placed the children at: the
/// raw uniform scale for the board's current size and orientation.
/// Exact-position expectations must use this scale, not
/// `window.font_scale()`: the style scale is quantized to whole
/// percent steps, so it can differ from the layout's scale by up to
/// half a percent - enough to shift a rounded coordinate by a pixel
/// on some window sizes.
pub fn board_scale(widgets: &Widgets) -> f64 {
    let board = widgets.board.allocation();
    Widgets::uniform_scale(
        board.width() as f64,
        board.height() as f64,
        widgets.portrait_mode(),
    )
}
