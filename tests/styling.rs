//! The stylesheet the game ships: it parses without warnings, and
//! every class the game flow applies has a rule. The gameplay
//! scenarios assert on classes without loading the styles, so this
//! suite closes the gap a stylesheet typo would otherwise leave open
//! until the game is run by hand.
//!
//! Headless by design: `build.rs` compiles `data/resources/style.css`
//! verbatim into the resource bundle (the flow suite's
//! `activate_sets_up_the_game` asserts the bundle exists), so the
//! source file is parsed here, under a strict log writer, without a
//! display or a window.

mod common;

use common::init_gtk;

use millionaire_quiz::window::{
    ANSWER_ENTER_CLASSES, ANSWER_EXIT_CLASS, ANSWER_GLOW_CLASS, ANSWER_SHAKE_CLASS,
    CORRECT_CLASSES, INCORRECT_CLASSES, QUESTION_ENTER_CLASSES, QUESTION_EXIT_CLASS,
};

// The warnings logged while the stylesheet parsed. GTK reports CSS
// syntax problems as warnings at parse time, so a clean parse leaves
// this empty. The whole suite runs on one thread, so a `RefCell`
// behind a thread-local is enough.
thread_local! {
    static WARNINGS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Record every warning, then pass it through to the default writer
/// so the normal log output stays intact. Installed before the
/// parse; this binary builds no window, so no other writer replaces
/// it (GLib allows one writer per process).
fn capture_warnings(
    level: gtk::glib::LogLevel,
    fields: &[gtk::glib::LogField<'_>],
) -> gtk::glib::LogWriterOutput {
    if level == gtk::glib::LogLevel::Warning {
        let message = fields
            .iter()
            .find(|field| field.key() == "MESSAGE")
            .and_then(|field| field.value_str())
            .unwrap_or_default()
            .to_owned();
        WARNINGS.with(|warnings| warnings.borrow_mut().push(message));
    }
    gtk::glib::log_writer_default(level, fields)
}

#[test]
fn the_stylesheet_parses_and_covers_the_applied_classes() {
    init_gtk();
    gtk::glib::log_set_writer_func(capture_warnings);

    let css = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/resources/style.css"
    ))
    .expect("style.css exists in the source tree");
    let provider = gtk::CssProvider::new();
    provider.load_from_data(&css);
    let warnings = WARNINGS.with(|warnings| std::mem::take(&mut *warnings.borrow_mut()));
    assert!(
        warnings.is_empty(),
        "the stylesheet logged parse warnings:\n{}",
        warnings.join("\n")
    );

    // The harness itself: a broken stylesheet must log a warning, so
    // the clean parse above is meaningful rather than vacuous.
    let broken = gtk::CssProvider::new();
    broken.load_from_data(".question { color: red");
    let warnings = WARNINGS.with(|warnings| std::mem::take(&mut *warnings.borrow_mut()));
    assert!(
        !warnings.is_empty(),
        "a broken stylesheet logged no warning: the parse check above proves nothing"
    );

    // Every class the game flow applies must have a rule, so a class
    // or keyframe rename in one place cannot silently strand the
    // other. The classes come from the public window surface, the
    // same one `game.rs` and the gameplay scenarios use.
    for class in [
        "btn-answer-pulse",
        QUESTION_ENTER_CLASSES[0],
        QUESTION_ENTER_CLASSES[1],
        ANSWER_ENTER_CLASSES[0],
        ANSWER_ENTER_CLASSES[1],
        QUESTION_EXIT_CLASS,
        ANSWER_EXIT_CLASS,
        ANSWER_GLOW_CLASS,
        ANSWER_SHAKE_CLASS,
    ]
    .into_iter()
    .chain(CORRECT_CLASSES)
    .chain(INCORRECT_CLASSES)
    {
        assert!(
            css.contains(&format!(".{class}")),
            "no `.{class}` rule in style.css"
        );
    }
}
