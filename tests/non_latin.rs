//! Tests for question content outside the Latin alphabet: the scripts
//! the README promises to support next. Two layers:
//!
//! - the plain validation tests below run everywhere: the question
//!   pipeline is UTF-8 end to end, the length limits count Unicode
//!   characters (not bytes), and the audience-answer format works with
//!   non-Latin headers.
//! - the ignored `board_fits_max_length_text` probe measures the real
//!   board with the system's fonts: it plays one max-length question
//!   per script, reports whether the answer labels are clipped and
//!   whether the question box is pushed off the board, and lists which
//!   scripts this machine has fonts for (the same check the import
//!   warning runs). It needs the system fonts, so it stays out of CI
//!   and out of the default run. Run it with:
//!
//! ```sh
//! cargo test --test non_latin -- --ignored --nocapture
//! ```

use millionaire_quiz::questions::{
    Question, collect_questions_errors, format_audience_answer, load_questions_from_path,
    missing_font_scripts,
};
use std::path::PathBuf;

/// One realistic question per script: CJK, Arabic, Farsi and accented
/// Latin (German, Italian, Spanish, Dutch), with lifelines written in
/// the same language.
const REALISTIC_TOML: &str = "\
[[questions]]
question = \"中国的首都是哪个城市？\"
answers = [\"北京\", \"上海\", \"广州\", \"深圳\"]
correct_answer = \"A\"
lifeline_fifty_fifty_hide = [\"B\", \"C\"]
lifeline_call_answer = \"我确定是北京。\"
lifeline_audience_answer = \"观众投票: A: 96% B: 1% C: 1% D: 2%\"

[[questions]]
question = \"日本の首都はどこですか？\"
answers = [\"東京\", \"大阪\", \"京都\", \"横浜\"]
correct_answer = \"A\"
lifeline_fifty_fifty_hide = [\"B\", \"C\"]
lifeline_call_answer = \"東京だと思います。\"
lifeline_audience_answer = \"観客の投票: A: 96% B: 1% C: 1% D: 2%\"

[[questions]]
question = \"ما هي عاصمة مصر؟\"
answers = [\"القاهرة\", \"الإسكندرية\", \"أسوان\", \"الأقصر\"]
correct_answer = \"A\"
lifeline_fifty_fifty_hide = [\"B\", \"C\"]
lifeline_call_answer = \"أعتقد أنها القاهرة.\"
lifeline_audience_answer = \"صوت الجمهور: A: 96% B: 1% C: 1% D: 2%\"

[[questions]]
question = \"پایتخت ایران کدام شهر است؟\"
answers = [\"تهران\", \"اصفهان\", \"شیراز\", \"تبریز\"]
correct_answer = \"A\"
lifeline_fifty_fifty_hide = [\"B\", \"C\"]
lifeline_call_answer = \"فکر می‌کنم تهران باشد.\"
lifeline_audience_answer = \"نظر تماشاگران: A: 96% B: 1% C: 1% D: 2%\"

[[questions]]
question = \"Wie heißt die Hauptstadt von Österreich?\"
answers = [\"Wien\", \"Graz\", \"Salzburg\", \"Innsbruck\"]
correct_answer = \"A\"
lifeline_fifty_fifty_hide = [\"B\", \"C\"]
lifeline_call_answer = \"Ich bin ziemlich sicher, es ist Wien.\"
lifeline_audience_answer = \"Das Publikum stimmt ab: A: 96% B: 1% C: 1% D: 2%\"

[[questions]]
question = \"Qual è la capitale d'Italia?\"
answers = [\"Roma\", \"Milano\", \"Napoli\", \"Torino\"]
correct_answer = \"A\"
lifeline_fifty_fifty_hide = [\"B\", \"C\"]
lifeline_call_answer = \"Sono abbastanza sicuro che sia Roma.\"
lifeline_audience_answer = \"Il pubblico vota: A: 96% B: 1% C: 1% D: 2%\"

[[questions]]
question = \"¿Cuál es la capital de España?\"
answers = [\"Madrid\", \"Barcelona\", \"Sevilla\", \"Valencia\"]
correct_answer = \"A\"
lifeline_fifty_fifty_hide = [\"B\", \"C\"]
lifeline_call_answer = \"Estoy bastante seguro de que es Madrid.\"
lifeline_audience_answer = \"El público vota: A: 96% B: 1% C: 1% D: 2%\"

[[questions]]
question = \"Wat is de hoofdstad van België?\"
answers = [\"Brussel\", \"Antwerpen\", \"Gent\", \"Brugge\"]
correct_answer = \"A\"
lifeline_fifty_fifty_hide = [\"B\", \"C\"]
lifeline_call_answer = \"Ik ben vrij zeker dat het Brussel is.\"
lifeline_audience_answer = \"Het publiek stemt: A: 96% B: 1% C: 1% D: 2%\"
";

/// A temp file path unique to this process.
fn temp_file(suffix: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "millionaire-quiz-non-latin-{suffix}-{}",
        std::process::id()
    ))
}

/// A valid question whose texts can be swapped per test.
fn question(text: &str) -> Question {
    Question {
        question: text.to_owned(),
        answers: std::array::from_fn(|_| "answer".to_owned()),
        correct_answer: 'A',
        money_earned_if_answered: "£100".to_owned(),
        lifeline_fifty_fifty_hide: ['B', 'C'],
        lifeline_call_answer: "call a friend".to_owned(),
        lifeline_audience_answer: "A: 96% B: 1% C: 1% D: 2%".to_owned(),
        milestone: false,
    }
}

/// A file with one question per script parses end to end: every
/// question validates and the texts round-trip unchanged.
#[test]
fn realistic_non_latin_files_load_and_validate() {
    let path = temp_file("realistic");
    std::fs::write(&path, REALISTIC_TOML).expect("could not write the scratch file");
    let questions =
        load_questions_from_path(&path).expect("the realistic file should load and validate");
    assert_eq!(questions.len(), 8, "one question per script");
    for loaded in &questions {
        loaded.validate().expect("every loaded question is valid");
    }
    let texts: Vec<&str> = questions.iter().map(|q| q.question.as_str()).collect();
    // The scripts arrive intact: no mojibake, no dropped marks.
    assert!(
        texts.contains(&"中国的首都是哪个城市？"),
        "Chinese round-trips"
    );
    assert!(
        texts.contains(&"日本の首都はどこですか？"),
        "Japanese round-trips"
    );
    assert!(texts.contains(&"ما هي عاصمة مصر؟"), "Arabic round-trips");
    assert!(
        texts.contains(&"پایتخت ایران کدام شهر است؟"),
        "Farsi round-trips"
    );
    assert!(
        texts.contains(&"Wie heißt die Hauptstadt von Österreich?"),
        "German round-trips"
    );
    assert!(
        texts.contains(&"Qual è la capitale d'Italia?"),
        "Italian round-trips"
    );
    assert!(
        texts.contains(&"¿Cuál es la capital de España?"),
        "Spanish round-trips"
    );
    assert!(
        texts.contains(&"Wat is de hoofdstad van België?"),
        "Dutch round-trips"
    );
    let _ = std::fs::remove_file(&path);
}

/// The length limits count Unicode characters, not bytes: a 406-char
/// CJK question (1218 bytes) fits, and so does an accented-Latin
/// question twice the byte count of its character count.
#[test]
fn limits_count_unicode_characters_not_bytes() {
    assert!(question(&"界".repeat(406)).validate().is_ok());
    let error = question(&"界".repeat(407)).validate().unwrap_err();
    assert!(error.contains("406"), "the limit is named: {error}");
    // 406 accented chars = 812 bytes: the limit is on chars.
    assert!(question(&"ü".repeat(406)).validate().is_ok());

    let mut swapped = question("fit?");
    swapped.answers[0] = "界".repeat(38);
    assert!(swapped.validate().is_ok());
    swapped.answers[0] = "界".repeat(39);
    let error = swapped.validate().unwrap_err();
    assert!(error.contains("38"), "the limit is named: {error}");

    let mut arabic = question("fit?");
    arabic.answers[0] = "اللغة".repeat(7) + "الل"; // 38 chars
    assert!(arabic.validate().is_ok());
}

/// The audience-answer format is found inside non-Latin headers: the
/// A-D entries sit after Arabic and Chinese text just as after
/// English.
#[test]
fn audience_entries_parse_inside_non_latin_headers() {
    assert_eq!(
        format_audience_answer("صوت الجمهور: A: 96% B: 1% C: 1% D: 2%"),
        "صوت الجمهور:\nA: 96%\nB: 1%\nC: 1%\nD: 2%"
    );
    assert_eq!(
        format_audience_answer("观众投票: A: 96% B: 1% C: 1% D: 2%"),
        "观众投票:\nA: 96%\nB: 1%\nC: 1%\nD: 2%"
    );
}

/// The distinct-text check compares whole Unicode strings: different
/// non-Latin questions are distinct, and identical ones are caught.
#[test]
fn distinct_text_checks_compare_full_unicode_texts() {
    let two_questions = |first: &str, second: &str| {
        format!(
            "\
[[questions]]
question = {first:?}
answers = [\"x\", \"y\", \"z\", \"w\"]
correct_answer = \"A\"
lifeline_fifty_fifty_hide = [\"B\", \"C\"]
lifeline_call_answer = \"call\"
lifeline_audience_answer = \"A: 1% B: 2% C: 3% D: 4%\"

[[questions]]
question = {second:?}
answers = [\"x\", \"y\", \"z\", \"w\"]
correct_answer = \"A\"
lifeline_fifty_fifty_hide = [\"B\", \"C\"]
lifeline_call_answer = \"call\"
lifeline_audience_answer = \"A: 1% B: 2% C: 3% D: 4%\"
"
        )
    };
    assert!(
        collect_questions_errors(&two_questions(
            "北京是中国的首都。",
            "東京は日本の首都です。"
        ))
        .is_empty(),
        "different non-Latin texts are distinct questions"
    );
    let errors = collect_questions_errors(&two_questions("ما هي عاصمة مصر؟", "ما هي عاصمة مصر؟"));
    assert!(
        errors.iter().any(|error| error.contains("more than once")),
        "identical Arabic texts are caught as duplicates: {errors:?}"
    );
}

// The board probe below needs GTK and real fonts, so it lives behind
// `ignore`. Everything after this line is for the manual run:
// `cargo test --test non_latin -- --ignored --nocapture`.

use gtk::prelude::*;
use millionaire_quiz::window::{MillionaireQuizWindow, Widgets};
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// Set an environment variable for the whole test run. Edition 2024
/// marks `std::env::set_var` unsafe (it is not thread-safe), but the
/// tests only call this from the `Once` in `probe_init`, before GTK or
/// any other thread starts.
fn set_test_env<K: AsRef<std::ffi::OsStr>, V: AsRef<std::ffi::OsStr>>(name: K, value: V) {
    // SAFETY: only called from `INIT.call_once` (see `probe_init`), so
    // no other thread has been created yet.
    unsafe { std::env::set_var(name, value) }
}

/// One probe question: a max-length question and max-length answers in
/// one script.
struct ProbeEntry {
    name: &'static str,
    question: String,
    answers: [String; 4],
}

/// The probe set: for each script the longest question and answers the
/// validation allows, so a pass means every shorter text also fits.
/// CJK and Arabic scripts use their widest repeated glyphs; the Latin
/// scripts use real accented words (their widths are plain Latin), and
/// the "Latin widest" entry pins the W×38 worst case of the currently
/// supported script as a reference.
fn probe_entries() -> Vec<ProbeEntry> {
    let repeat = |text: &str, chars: usize| {
        let mut repeated = text.repeat(chars / text.chars().count() + 1);
        repeated.truncate(
            repeated
                .char_indices()
                .nth(chars)
                .map(|(index, _)| index)
                .unwrap_or(repeated.len()),
        );
        repeated
    };
    let long_words = |words: [&str; 4]| std::array::from_fn(|i| words[i].to_owned());
    vec![
        ProbeEntry {
            name: "Chinese",
            question: repeat("界", 406),
            answers: std::array::from_fn(|_| repeat("界", 38)),
        },
        ProbeEntry {
            name: "Japanese",
            question: repeat("あ", 406),
            answers: std::array::from_fn(|_| repeat("あ", 38)),
        },
        ProbeEntry {
            name: "Arabic",
            question: repeat("اللغة", 406),
            answers: std::array::from_fn(|_| repeat("اللغة", 38)),
        },
        ProbeEntry {
            name: "Farsi",
            question: repeat("فارسی", 406),
            answers: std::array::from_fn(|_| repeat("فارسی", 38)),
        },
        ProbeEntry {
            name: "German",
            question: "Wie heißt der längste deutsche Begriff?".to_owned(),
            answers: long_words([
                "Donaudampfschifffahrtsgesellschaft",
                "Bundesausbildungsförderungsgesetz",
                "Rindfleischetikettierungsgesetz",
                "Kraftfahrzeughaftpflichtversicherung",
            ]),
        },
        ProbeEntry {
            name: "Italian",
            question: "Qual è la parola italiana più lunga?".to_owned(),
            answers: long_words([
                "precipitevolissimevolmente",
                "incontrovertibilmente",
                "particolareggiatamente",
                "aerotermonavigazione",
            ]),
        },
        ProbeEntry {
            name: "Spanish",
            question: "¿Cuál es la palabra española más larga?".to_owned(),
            answers: long_words([
                "electroencefalografista",
                "esternocleidomastoideo",
                "otorrinolaringólogo",
                "desoxirribonucleico",
            ]),
        },
        ProbeEntry {
            name: "Dutch",
            question: "Wat is het langste Nederlandse woord?".to_owned(),
            answers: long_words([
                "meervoudigepersoonlijkheidsstoornis",
                "arbeidsongeschiktheidsverzekering",
                "vertegenwoordigingsbevoegdheid",
                "aansprakelijkheidsverzekering",
            ]),
        },
        ProbeEntry {
            name: "Latin widest",
            question: repeat("W", 406),
            answers: std::array::from_fn(|_| repeat("W", 38)),
        },
    ]
}

/// The probe file: the entries as a TOML question set.
fn probe_toml(entries: &[ProbeEntry]) -> String {
    entries
        .iter()
        .map(|entry| {
            format!(
                "\
[[questions]]
question = {:?}
answers = [{:?}, {:?}, {:?}, {:?}]
correct_answer = \"A\"
lifeline_fifty_fifty_hide = [\"B\", \"C\"]
lifeline_call_answer = \"call a friend\"
lifeline_audience_answer = \"A: 96% B: 1% C: 1% D: 2%\"

",
                entry.question,
                entry.answers[0],
                entry.answers[1],
                entry.answers[2],
                entry.answers[3]
            )
        })
        .collect()
}

/// Point the user data dir at a scratch dir holding the probe file,
/// then initialize GTK. Returns the scratch root so the test can clean
/// it up.
fn probe_init() -> PathBuf {
    static INIT: std::sync::Once = std::sync::Once::new();
    let root = std::env::temp_dir().join(format!(
        "millionaire-quiz-non-latin-board-{}",
        std::process::id()
    ));
    INIT.call_once(|| {
        set_test_env("XDG_DATA_HOME", root.join("data"));
        set_test_env("XDG_CONFIG_HOME", root.join("config"));
        let data_dir = root
            .join("data")
            .join("io.github.angeloorru.millionaire-quiz");
        std::fs::create_dir_all(&data_dir).expect("could not create the scratch data dir");
        std::fs::write(
            data_dir.join("questions.toml"),
            probe_toml(&probe_entries()),
        )
        .expect("could not write the probe questions file");
        let config_dir = root
            .join("config")
            .join("io.github.angeloorru.millionaire-quiz");
        std::fs::create_dir_all(&config_dir).expect("could not create the scratch config dir");
        std::fs::write(config_dir.join("settings.toml"), "currency = \"GBP\"\n")
            .expect("could not write the settings file");
        // Mute the sounds like the other test binaries.
        set_test_env("MILLIONAIRE_QUIZ_SILENT", "1");
        gtk::init().expect("failed to initialize GTK");
        adw::init().expect("failed to initialize Adwaita");
    });
    root
}

/// Pump the main context until `condition` holds or the deadline
/// passes.
fn wait_until(deadline: Instant, mut condition: impl FnMut() -> bool) -> bool {
    while Instant::now() < deadline && !condition() {
        gtk::glib::MainContext::default().iteration(false);
    }
    condition()
}

/// Play the probe file and report, per script, whether the answer
/// labels are clipped and whether the question box is pushed off the
/// board. Both numbers scale with the window, so the comparison is
/// meaningful at any font scale; the printed rows are measured at the
/// default window size.
#[test]
#[ignore = "needs system fonts for every script; run with: cargo test --test non_latin -- --ignored --nocapture"]
fn board_fits_max_length_text() {
    let root = probe_init();
    let entries = probe_entries();
    let by_question: HashMap<String, &str> = entries
        .iter()
        .map(|entry| (entry.question.clone(), entry.name))
        .collect();

    let app = adw::Application::builder()
        .application_id("io.github.angeloorru.millionaire-quiz.test")
        .build();
    let _ = app.register(gtk::gio::Cancellable::NONE);
    let window = MillionaireQuizWindow::new(&app);
    let widgets = window.widgets();
    widgets.btn_start.emit_clicked();
    window.present();
    assert!(
        wait_until(Instant::now() + Duration::from_secs(5), || {
            window.width() > 0 && widgets.answer_buttons[0].allocation().width() > 0
        }),
        "the window was not allocated"
    );
    println!(
        "board font scale: {:.3} (1.0 = the design size)",
        widgets.font_scale()
    );

    // The game plays the whole probe set (fewer than 15 questions).
    let total = window.state().borrow().game_questions().len();
    assert_eq!(total, entries.len(), "the probe set did not load");

    // The static answer geometry, from the design constants in
    // `widgets.rs` and `style.css`: the button is 480 design px with a
    // 1px border each side; the letter badge takes 44 (its min-width)
    // plus a 12px left margin; the row leaves 8px of spacing. The
    // answer label gets the rest: 414 design px at scale 1. Computed
    // analytically - measured allocations race the generated CSS.
    // The question box is the design rect (990x90, bottom edge at
    // y 504), which grows upward over its natural height when the
    // text is long.
    let scale = widgets.font_scale();
    let available = ((480.0 - 2.0 - 44.0 - 12.0 - 8.0) * scale).round() as i32;
    let button = &widgets.answer_buttons[0];
    let board = button.parent().expect("the button hangs from the board");
    let extra = board.allocation().height() - (Widgets::DESIGN_HEIGHT * scale).round() as i32;
    let question_box = (990.0 * scale).round() as i32;
    let question_bottom = ((414.0 + 90.0) * scale).round() as i32 + extra;

    let mut rows = Vec::new();
    for _ in 0..total {
        let name = by_question
            .get(widgets.lbl_question.text().as_str())
            .copied()
            .expect("the board shows a probe question");
        let mut widest_answer = 0;
        for label in &widgets.answer_labels {
            let (_, natural, _, _) = label.measure(gtk::Orientation::Horizontal, -1);
            widest_answer = widest_answer.max(natural);
        }
        let (_, question_height, _, _) = widgets
            .lbl_question
            .measure(gtk::Orientation::Vertical, question_box);
        let question_top = question_bottom - question_height.max((90.0 * scale).round() as i32);
        rows.push((name, widest_answer - available, question_top));
        // The next question's texts are set synchronously; the
        // measurements above need no allocation pass, so there is
        // nothing to wait for.
        window.on_correct_answer();
    }

    println!(
        "{:<14} {:>10} {:>10} {:>10} {:>12}",
        "script", "answer", "space", "clipped", "question top"
    );
    for (name, clipped, question_top) in rows {
        println!(
            "{name:<14} {:>10} {available:>10} {clipped:>10} {question_top:>12}",
            clipped + available
        );
    }
    println!(
        "clipped > 0 means the answer text pokes out of its button; question top < 0 means the question is pushed off the board's top."
    );

    // The same window's fonts: which scripts does this machine cover,
    // through the same check the import warning runs.
    let coverage_path = temp_file("coverage");
    std::fs::write(&coverage_path, REALISTIC_TOML).expect("could not write the scratch file");
    let realistic =
        load_questions_from_path(&coverage_path).expect("the realistic file should load");
    let missing = missing_font_scripts(&window.pango_context(), &realistic);
    let missing_text = if missing.is_empty() {
        "none".to_owned()
    } else {
        missing.join(", ")
    };
    println!("scripts without fonts on this machine: {missing_text}");
    let _ = std::fs::remove_file(&coverage_path);

    window.close();
    let _ = std::fs::remove_dir_all(&root);
}
