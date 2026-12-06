//! Integration tests for the question data and the TOML loader.

use millionaire_quiz::questions::{
    embedded_questions, load_questions_from_path, pick_questions, Question, GAME_QUESTION_COUNT,
};
use std::path::{Path, PathBuf};

/// A unique scratch path in the temp dir, so parallel tests never
/// collide.
fn temp_file(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("millionaire-quiz-{}-{name}", std::process::id()))
}

fn write_temp(name: &str, contents: &str) -> PathBuf {
    let path = temp_file(name);
    std::fs::write(&path, contents).expect("could not write the temp file");
    path
}

const VALID_TOML: &str = "\
[[questions]]
question = \"First question?\"
answers = [\"one\", \"two\", \"three\", \"four\"]
correct_answer = \"B\"
money_earned_if_answered = \"£1\"
lifeline_fifty_fifty_hide = [\"A\", \"D\"]
lifeline_call_answer = \"call a friend\"
lifeline_audience_answer = \"ask the audience\"

[[questions]]
question = \"Second question?\"
answers = [\"1\", \"2\", \"3\", \"4\"]
correct_answer = \"C\"
money_earned_if_answered = \"£2\"
lifeline_fifty_fifty_hide = [\"A\", \"B\"]
lifeline_call_answer = \"call a friend\"
lifeline_audience_answer = \"ask the audience\"
milestone = true
";

#[test]
fn embedded_questions_are_consistent() {
    let questions = embedded_questions();
    assert_eq!(questions.len(), 15);

    for (index, question) in questions.iter().enumerate() {
        if let Err(error) = question.validate() {
            panic!("question {index} is invalid: {error}");
        }
    }

    // The show's safe havens: £1,000 (question 5), £32,000 (question 10)
    // and £1,000,000 (question 15).
    let milestones: Vec<usize> = questions
        .iter()
        .enumerate()
        .filter_map(|(index, question)| question.milestone.then_some(index))
        .collect();
    assert_eq!(milestones, [4, 9, 14]);

    assert_eq!(
        questions.last().unwrap().money_earned_if_answered,
        "£1,000,000"
    );
}

#[test]
fn packaged_toml_matches_the_embedded_questions() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/resources/questions.toml");

    let packaged = load_questions_from_path(&path).expect("the packaged TOML must load");

    assert_eq!(
        &packaged,
        embedded_questions(),
        "the packaged TOML and the embedded set drifted apart"
    );
}

#[test]
fn questions_load_from_a_valid_toml_file() {
    let path = write_temp("valid.toml", VALID_TOML);

    let questions = load_questions_from_path(&path).expect("the valid file must load");
    assert_eq!(questions.len(), 2);
    assert_eq!(questions[0].question, "First question?");
    assert_eq!(questions[0].answers[1], "two");
    assert_eq!(questions[0].correct_answer, 'B');
    assert_eq!(questions[1].money_earned_if_answered, "£2");
    assert!(
        !questions[0].milestone,
        "an absent milestone should default to false"
    );
    assert!(questions[1].milestone, "an explicit milestone should load");

    std::fs::remove_file(&path).ok();
}

#[test]
fn a_question_that_fails_validation_rejects_the_file() {
    let invalid = VALID_TOML.replace("correct_answer = \"B\"", "correct_answer = \"E\"");
    let path = write_temp("invalid-answer.toml", &invalid);

    let error = load_questions_from_path(&path).expect_err("the invalid file must not load");
    assert!(
        error.contains("question 0"),
        "the error does not name the offending question: {error}"
    );

    std::fs::remove_file(&path).ok();
}

/// Every validation rule rejects its question: the checks are the guard
/// between a user's questions file and the game (a bad `correct_answer`
/// would otherwise panic in `answer_index`).
#[test]
fn validation_rejects_each_bad_question() {
    let base = embedded_questions()[0].clone();
    assert!(base.validate().is_ok(), "the base question must be valid");

    let mutate = |change: fn(&mut Question)| {
        let mut question = base.clone();
        change(&mut question);
        question
    };

    let cases: [(&str, Question, &str); 11] = [
        (
            "empty question text",
            mutate(|q| q.question = "   ".to_owned()),
            "the question text is empty",
        ),
        (
            "empty answer",
            mutate(|q| q.answers[1] = "".to_owned()),
            "an answer is empty",
        ),
        (
            "correct answer outside A-D",
            mutate(|q| q.correct_answer = 'E'),
            "is not A-D",
        ),
        (
            "money without a currency symbol",
            mutate(|q| q.money_earned_if_answered = "100".to_owned()),
            "does not start with a supported currency symbol",
        ),
        (
            "money with an unsupported symbol",
            mutate(|q| q.money_earned_if_answered = "¥100".to_owned()),
            "does not start with a supported currency symbol",
        ),
        (
            "money without a number",
            mutate(|q| q.money_earned_if_answered = "£".to_owned()),
            "the money has no number",
        ),
        (
            "50/50 hides the same answer twice",
            mutate(|q| q.lifeline_fifty_fifty_hide = ['B', 'B']),
            "hides the same answer twice",
        ),
        (
            "50/50 hides an invalid answer",
            mutate(|q| q.lifeline_fifty_fifty_hide = ['B', 'E']),
            "hides invalid answer E",
        ),
        (
            "50/50 hides the correct answer",
            mutate(|q| q.lifeline_fifty_fifty_hide = ['A', 'B']),
            "hides the correct answer",
        ),
        (
            "empty call answer",
            mutate(|q| q.lifeline_call_answer = "".to_owned()),
            "a lifeline answer is empty",
        ),
        (
            "whitespace-only audience answer",
            mutate(|q| q.lifeline_audience_answer = "  ".to_owned()),
            "a lifeline answer is empty",
        ),
    ];

    for (name, question, expected) in cases {
        let error = question
            .validate()
            .expect_err("the bad question must not validate");
        assert!(
            error.contains(expected),
            "{name}: expected \"{expected}\" in the error, got: {error}"
        );
    }
}

/// A prize may be written in any of the supported currencies: the
/// display currency swaps the symbol, so the file does not force the
/// pound.
#[test]
fn prizes_in_any_supported_currency_validate() {
    let mut question = embedded_questions()[0].clone();
    for prize in ["£100", "€100", "$100"] {
        question.money_earned_if_answered = prize.to_owned();
        assert!(
            question.validate().is_ok(),
            "the prize {prize} should validate"
        );
    }
}

#[test]
fn malformed_toml_is_rejected() {
    let path = write_temp("malformed.toml", "[[questions");

    let error = load_questions_from_path(&path).expect_err("malformed TOML must not load");
    assert!(!error.is_empty());

    std::fs::remove_file(&path).ok();
}

#[test]
fn an_empty_question_set_is_rejected() {
    let path = write_temp("empty.toml", "# nothing but a comment\n");

    let error = load_questions_from_path(&path).expect_err("an empty set must not load");
    assert!(
        error.contains("empty"),
        "the error does not explain the problem: {error}"
    );

    std::fs::remove_file(&path).ok();
}

#[test]
fn a_missing_file_is_an_error() {
    let missing = Path::new("/nonexistent/millionaire-quiz-questions.toml");
    assert!(load_questions_from_path(missing).is_err());
}

#[test]
fn a_small_pool_plays_in_full_in_order() {
    let pool = &embedded_questions()[..3];

    let picked = pick_questions(pool, GAME_QUESTION_COUNT);

    assert_eq!(picked.len(), 3);
    for (index, question) in picked.iter().enumerate() {
        assert_eq!(question.question, pool[index].question);
    }
}

#[test]
fn a_large_pool_is_sampled_down_to_the_game_size() {
    // A pool bigger than one game, like a custom question file with
    // more than 10 entries.
    let mut pool = embedded_questions().to_vec();
    for index in 0..3 {
        pool.push(Question {
            question: format!("Extra question {index}?"),
            answers: ["a", "b", "c", "d"].map(str::to_owned),
            correct_answer: 'A',
            money_earned_if_answered: format!("£{index}"),
            lifeline_fifty_fifty_hide: ['B', 'C'],
            lifeline_call_answer: "call".to_owned(),
            lifeline_audience_answer: "audience".to_owned(),
            milestone: false,
        });
    }
    assert!(pool.len() > GAME_QUESTION_COUNT);

    let picked = pick_questions(&pool, GAME_QUESTION_COUNT);

    assert_eq!(picked.len(), GAME_QUESTION_COUNT);
    // Every picked question comes from the pool, exactly once.
    let mut questions: Vec<&str> = picked.iter().map(|q| q.question.as_str()).collect();
    questions.sort_unstable();
    questions.dedup();
    assert_eq!(
        questions.len(),
        GAME_QUESTION_COUNT,
        "a question was picked twice"
    );
    for question in &picked {
        assert!(
            pool.iter()
                .any(|candidate| candidate.question == question.question),
            "a picked question is not in the pool"
        );
    }
    // The picked questions keep their file order.
    let indices: Vec<usize> = picked
        .iter()
        .map(|question| {
            pool.iter()
                .position(|candidate| candidate.question == question.question)
                .expect("picked question is in the pool")
        })
        .collect();
    assert!(
        indices.windows(2).all(|pair| pair[0] < pair[1]),
        "file order lost"
    );
}
