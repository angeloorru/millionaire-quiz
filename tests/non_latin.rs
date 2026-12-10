//! Tests for question content outside the Latin alphabet: the scripts
//! the README promises to support next.
//!
//! These validation tests run everywhere: the question pipeline is
//! UTF-8 end to end, the length limits count Unicode characters (not
//! bytes), and the audience-answer format works with non-Latin
//! headers.
//!
//! The board-fit probe that measures the real board against the
//! system's fonts lives in `examples/non_latin_board_probe.rs`: it
//! needs the script fonts, so it is a tool, not a test. Run it with:
//!
//! ```sh
//! cargo run --example non_latin_board_probe
//! ```

use millionaire_quiz::questions::{
    Question, collect_questions_errors, format_audience_answer, load_questions_from_path,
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

    // The answer caps follow the script: CJK at 20, Arabic-script at
    // 32 (the wider glyphs fill the button sooner; the probe in
    // `examples/non_latin_board_probe.rs` measured the fit).
    let mut swapped = question("fit?");
    swapped.answers[0] = "界".repeat(20);
    assert!(swapped.validate().is_ok());
    swapped.answers[0] = "界".repeat(21);
    let error = swapped.validate().unwrap_err();
    assert!(error.contains("20"), "the limit is named: {error}");

    let mut arabic = question("fit?");
    arabic.answers[0] = "اللغة".repeat(6) + "ال"; // 32 chars
    assert!(arabic.validate().is_ok());
    arabic.answers[0] = "اللغة".repeat(6) + "الل"; // 33 chars
    let error = arabic.validate().unwrap_err();
    assert!(error.contains("32"), "the limit is named: {error}");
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
