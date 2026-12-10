//! The non-Latin board probe: plays one max-length question per
//! script through the real board and reports, per script, whether
//! the answer labels are clipped and whether the question box is
//! pushed off the board. The measurements are only meaningful with
//! the system fonts for every script installed (the same check the
//! import warning runs), so this is a tool, not a test: run it on a
//! machine with the script fonts and read the printed rows.
//!
//! ```sh
//! cargo run --example non_latin_board_probe
//! ```

use gtk::prelude::*;
use millionaire_quiz::questions::{load_questions_from_path, missing_font_scripts};
use millionaire_quiz::window::{MillionaireQuizWindow, Widgets};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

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

/// Set an environment variable for the whole run. Edition 2024 marks
/// `std::env::set_var` unsafe (it is not thread-safe), but this runs
/// only from the `Once` in `init`, before GTK or any other thread
/// starts.
fn set_env<K: AsRef<std::ffi::OsStr>, V: AsRef<std::ffi::OsStr>>(name: K, value: V) {
    // SAFETY: only called from `INIT.call_once` (see `init`), so no
    // other thread has been created yet.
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
/// CJK and Arabic scripts use their widest repeated glyphs at their
/// per-script answer limits; the Latin scripts use real accented words
/// (their widths are plain Latin), and the "Latin widest" entry pins
/// the W×38 worst case of the currently supported script as a
/// reference.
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
            answers: std::array::from_fn(|_| repeat("界", 20)),
        },
        ProbeEntry {
            name: "Japanese",
            question: repeat("あ", 406),
            answers: std::array::from_fn(|_| repeat("あ", 20)),
        },
        ProbeEntry {
            name: "Arabic",
            question: repeat("اللغة", 406),
            answers: std::array::from_fn(|_| repeat("اللغة", 32)),
        },
        ProbeEntry {
            name: "Farsi",
            question: repeat("فارسی", 406),
            answers: std::array::from_fn(|_| repeat("فارسی", 32)),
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
/// then initialize GTK. Returns the scratch root so the probe can
/// clean it up.
fn init() -> PathBuf {
    static INIT: std::sync::Once = std::sync::Once::new();
    let root = std::env::temp_dir().join(format!(
        "millionaire-quiz-non-latin-board-{}",
        std::process::id()
    ));
    INIT.call_once(|| {
        set_env("XDG_DATA_HOME", root.join("data"));
        set_env("XDG_CONFIG_HOME", root.join("config"));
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
        // Mute the sounds: the probe presents the game window.
        set_env("MILLIONAIRE_QUIZ_SILENT", "1");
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
fn main() {
    let root = init();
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
