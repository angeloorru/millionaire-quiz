//! Integration tests for the question data and the TOML loader.

mod common;

use common::temp_file;
use millionaire_quiz::questions::{
    GAME_QUESTION_COUNT, LADDER_PRIZES, MILESTONE_POSITIONS, Question, Tier, assign_ladder,
    collect_questions_errors, draw_for_game, draw_game_questions, draw_tiered_game_questions,
    embedded_questions, format_audience_answer, install_user_questions_at, load_play_history_from,
    load_questions_from_path, pick_questions, save_play_history_to,
};
use std::path::{Path, PathBuf};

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
lifeline_audience_answer = \"The audience has voted: A: 96% B: 1% C: 1% D: 2%\"

[[questions]]
question = \"Second question?\"
answers = [\"1\", \"2\", \"3\", \"4\"]
correct_answer = \"C\"
money_earned_if_answered = \"£2\"
lifeline_fifty_fifty_hide = [\"A\", \"B\"]
lifeline_call_answer = \"call a friend\"
lifeline_audience_answer = \"The audience has voted: A: 96% B: 1% C: 1% D: 2%\"
milestone = true
";

#[test]
fn embedded_questions_are_consistent() {
    let questions = embedded_questions();
    assert_eq!(questions.len(), 156);

    for (index, question) in questions.iter().enumerate() {
        if let Err(error) = question.validate() {
            panic!("question {index} is invalid: {error}");
        }
    }

    // The tiered ladder needs enough of each tier for six full games
    // of 4/4/4/3 blocks: 90 easy, 24 medium, 24 hard and 18 genius.
    let count = |tier: Tier| {
        questions
            .iter()
            .filter(|question| question.tier() == Some(tier))
            .count()
    };
    assert_eq!(count(Tier::Easy), 90);
    assert_eq!(count(Tier::Medium), 24);
    assert_eq!(count(Tier::Hard), 24);
    assert_eq!(count(Tier::Genius), 18);
    assert!(
        questions.iter().all(|question| question.tier().is_some()),
        "every bundled question carries a level"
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
fn duplicate_question_texts_are_rejected() {
    let toml = "\
[[questions]]
question = \"Same question?\"
answers = [\"one\", \"two\", \"three\", \"four\"]
correct_answer = \"A\"
lifeline_fifty_fifty_hide = [\"B\", \"C\"]
lifeline_call_answer = \"call a friend\"
lifeline_audience_answer = \"A: 96% B: 1% C: 1% D: 2%\"

[[questions]]
question = \"Same question?\"
answers = [\"five\", \"six\", \"seven\", \"eight\"]
correct_answer = \"B\"
lifeline_fifty_fifty_hide = [\"A\", \"C\"]
lifeline_call_answer = \"call a friend\"
lifeline_audience_answer = \"A: 1% B: 96% C: 1% D: 2%\"
";
    assert_eq!(
        collect_questions_errors(toml),
        ["question 2: the same question text appears more than once in the set"]
    );
}

#[test]
fn a_file_without_money_fields_loads() {
    let toml = "\
[[questions]]
question = \"First question?\"
answers = [\"one\", \"two\", \"three\", \"four\"]
correct_answer = \"B\"
lifeline_fifty_fifty_hide = [\"A\", \"D\"]
lifeline_call_answer = \"call a friend\"
lifeline_audience_answer = \"A: 1% B: 1% C: 1% D: 1%\"
";
    let path = write_temp("no-money.toml", toml);

    let questions = load_questions_from_path(&path).expect("a file without money fields must load");

    assert_eq!(questions.len(), 1);
    // The default fills the slot; the game replaces it with the
    // ladder's prize anyway.
    assert_eq!(questions[0].money_earned_if_answered, "£100");
    assert!(!questions[0].milestone);
    assert_eq!(questions[0].level, None, "an absent level defaults to none");

    std::fs::remove_file(&path).ok();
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
        error.contains("question 1"),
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

    let cases: [(&str, Question, &str); 17] = [
        (
            "empty question text",
            mutate(|q| q.question = "   ".to_owned()),
            "the question text is empty",
        ),
        (
            "empty answer",
            mutate(|q| q.answers[1] = String::new()),
            "an answer is empty",
        ),
        (
            "correct answer outside A-D",
            mutate(|q| q.correct_answer = 'E'),
            "is not A-D",
        ),
        (
            "lower-case correct answer outside A-D",
            mutate(|q| q.correct_answer = 'e'),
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
            "money without a number right after the symbol",
            mutate(|q| q.money_earned_if_answered = "£%40".to_owned()),
            "no number right after the currency symbol",
        ),
        (
            "money with letters after the number",
            mutate(|q| q.money_earned_if_answered = "£100A".to_owned()),
            "the money is not a number",
        ),
        (
            "50/50 hides the same answer twice",
            mutate(|q| q.lifeline_fifty_fifty_hide = ['B', 'B']),
            "hides the same answer twice",
        ),
        (
            "50/50 hides the same answer in mixed case",
            mutate(|q| q.lifeline_fifty_fifty_hide = ['B', 'b']),
            "hides the same answer twice",
        ),
        (
            "50/50 hides the correct answer in lower case",
            mutate(|q| q.lifeline_fifty_fifty_hide = ['a', 'C']),
            "hides the correct answer",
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
            mutate(|q| q.lifeline_call_answer = String::new()),
            "a lifeline answer is empty",
        ),
        (
            "whitespace-only audience answer",
            mutate(|q| q.lifeline_audience_answer = "  ".to_owned()),
            "a lifeline answer is empty",
        ),
        (
            "unknown level",
            mutate(|q| q.level = Some("expert".to_owned())),
            "is not one of easy, medium, hard or genius",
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

/// The prize is a plain number after the symbol: digits, thousands
/// separators and spaces are fine, anything else is rejected.
#[test]
fn money_accepts_only_number_styles() {
    let mut question = embedded_questions()[0].clone();

    for prize in ["£100", "€1,000", "$1.000", "£1 000", "£1,000,000"] {
        question.money_earned_if_answered = prize.to_owned();
        assert!(
            question.validate().is_ok(),
            "the prize {prize} should validate"
        );
    }
    for prize in ["£100A", "£100!", "£100£", "£100$", "£1,000.50A"] {
        question.money_earned_if_answered = prize.to_owned();
        let error = question
            .validate()
            .expect_err("the junk prize should not validate");
        assert!(
            error.contains("the money is not a number"),
            "{prize}: expected a number error, got: {error}"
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

/// The question names of a picked order, sorted: the order-agnostic
/// fingerprint used by the shuffle assertions.
fn sorted_names(picked: &[Question]) -> Vec<&str> {
    let mut names: Vec<&str> = picked.iter().map(|q| q.question.as_str()).collect();
    names.sort_unstable();
    names
}

/// The game owns the ladder: whatever prizes the questions carry,
/// `assign_ladder` replaces them with the show's prizes by position
/// and puts the havens at their fixed rungs.
#[test]
fn assign_ladder_stamps_the_show_prizes() {
    let mut questions = embedded_questions()[..GAME_QUESTION_COUNT].to_vec();
    // Shuffle so the stamps do not line up with the bank's own values.
    questions.rotate_left(3);
    let stamped = assign_ladder(questions);

    for (index, question) in stamped.iter().enumerate() {
        assert_eq!(
            question.money_earned_if_answered, LADDER_PRIZES[index],
            "wrong prize stamped on position {index}"
        );
        assert_eq!(
            question.milestone,
            MILESTONE_POSITIONS.contains(&index),
            "wrong haven flag on position {index}"
        );
    }

    // A short custom set gets the ladder's bottom rungs: no havens.
    let short = assign_ladder(embedded_questions()[..3].to_vec());
    for (index, question) in short.iter().enumerate() {
        assert_eq!(question.money_earned_if_answered, LADDER_PRIZES[index]);
        assert!(!question.milestone, "a short game has no havens");
    }
}

/// The game order is shuffled: a series of seeded picks of the same
/// pool comes out in different permutations of the full pool. A single
/// pair of picks could legitimately coincide - a random shuffle may
/// repeat - and the tests share the process-wide GLib RNG, so other
/// tests' draws can shift the picks; a series makes a false failure
/// astronomically unlikely instead.
#[test]
fn a_picked_game_is_shuffled() {
    gtk::glib::random_set_seed(42);
    let pool = &embedded_questions()[..4];

    let mut expected: Vec<&str> = pool.iter().map(|q| q.question.as_str()).collect();
    expected.sort_unstable();

    let mut orders = std::collections::HashSet::new();
    for _ in 0..20 {
        let pick = pick_questions(pool, GAME_QUESTION_COUNT);
        assert_eq!(
            sorted_names(&pick),
            expected,
            "every pick must be the full pool"
        );
        orders.insert(pick.iter().map(|q| q.question.clone()).collect::<Vec<_>>());
    }
    assert!(
        orders.len() > 1,
        "twenty seeded games all came out in the same order"
    );
}

/// A small pool plays in full; the game order is a shuffle of the
/// file, so only the set is guaranteed.
#[test]
fn a_small_pool_plays_in_full() {
    let pool = &embedded_questions()[..3];

    let picked = pick_questions(pool, GAME_QUESTION_COUNT);

    assert_eq!(picked.len(), 3);
    let mut picked: Vec<&str> = picked.iter().map(|q| q.question.as_str()).collect();
    let mut expected: Vec<&str> = pool.iter().map(|q| q.question.as_str()).collect();
    picked.sort_unstable();
    expected.sort_unstable();
    assert_eq!(picked, expected, "the pool must play in full");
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
            level: None,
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
    // The game order is a shuffle: nothing about file order is
    // guaranteed.
}

/// The uniform no-repeat cycle: consecutive games play disjoint
/// question sets until the bank runs out. With 90 unlevelled
/// questions and 15 per game, six games cover the whole bank; the
/// seventh starts a new cycle with a fresh draw from everything. The
/// levelled bank keeps this path through `draw_game_questions` only
/// for files without levels; its own cycle is the tiered one below.
#[test]
fn the_cycle_plays_the_bank_before_repeating() {
    let mut bank: Vec<Question> = embedded_questions()[..90].to_vec();
    for question in &mut bank {
        question.level = None;
    }
    let mut history = std::collections::HashSet::new();
    let mut games: Vec<Vec<String>> = Vec::new();
    for _ in 0..6 {
        let (picked, next) = draw_game_questions(&bank, GAME_QUESTION_COUNT, &history);
        let names: Vec<String> = picked
            .iter()
            .map(|question| question.question.clone())
            .collect();
        for earlier in &games {
            assert!(
                earlier.iter().all(|name| !names.contains(name)),
                "a question repeated before the bank ran out"
            );
        }
        history = next;
        games.push(names);
    }

    // Six games play the whole 90-question bank, none twice.
    let seen: std::collections::HashSet<&str> =
        games.iter().flatten().map(String::as_str).collect();
    assert_eq!(seen.len(), 90, "the first six games repeat a question");

    // The seventh game finds nothing unseen and starts a new cycle
    // with a fresh draw from the whole bank; the game after it
    // repeats none of its questions.
    let (picked, next) = draw_game_questions(&bank, GAME_QUESTION_COUNT, &history);
    let names: std::collections::HashSet<&str> = picked
        .iter()
        .map(|question| question.question.as_str())
        .collect();
    assert_eq!(names.len(), GAME_QUESTION_COUNT);
    assert_eq!(
        next.len(),
        GAME_QUESTION_COUNT,
        "the new cycle starts from this game"
    );
    let (after, _) = draw_game_questions(&bank, GAME_QUESTION_COUNT, &next);
    assert!(
        after
            .iter()
            .all(|question| !names.contains(question.question.as_str())),
        "the new cycle repeated a question from the game that started it"
    );
}

/// A pool with the given per-tier counts, built from the first
/// embedded question: the text is unique per slot, the level set as
/// asked.
fn tiered_pool(spec: &[(Option<&str>, usize)], prefix: &str) -> Vec<Question> {
    spec.iter()
        .enumerate()
        .flat_map(|(group, (level, count))| {
            (0..*count).map(move |index| {
                let mut question = embedded_questions()[0].clone();
                question.question = format!("{prefix} {group} {index}?");
                question.level = level.map(str::to_owned);
                question
            })
        })
        .collect()
}

#[test]
fn a_question_level_is_optional_and_loads_the_four_names() {
    let toml = "\
[[questions]]
question = \"First question?\"
answers = [\"one\", \"two\", \"three\", \"four\"]
correct_answer = \"B\"
level = \"genius\"
lifeline_fifty_fifty_hide = [\"A\", \"D\"]
lifeline_call_answer = \"call a friend\"
lifeline_audience_answer = \"A: 1% B: 1% C: 1% D: 1%\"
";
    let path = write_temp("levelled.toml", toml);
    let questions = load_questions_from_path(&path).expect("the levelled file must load");
    assert_eq!(questions[0].level.as_deref(), Some("genius"));
    assert_eq!(questions[0].tier(), Some(Tier::Genius));

    // The four names are exactly the ladder's tiers, in ladder order,
    // and their quotas fill one game.
    let names: Vec<&str> = Tier::ALL.iter().map(|tier| tier.name()).collect();
    assert_eq!(names, ["easy", "medium", "hard", "genius"]);
    assert_eq!(
        Tier::ALL.iter().map(|tier| tier.quota()).sum::<usize>(),
        GAME_QUESTION_COUNT,
        "the tier quotas must fill one game"
    );
    // Case and surrounding spaces never matter: the author's casing
    // is normalised to the canonical names.
    for tier in Tier::ALL {
        assert_eq!(Tier::from_name(tier.name()), Some(tier));
        let sloppy = format!(" {} ", tier.name().to_uppercase());
        assert_eq!(Tier::from_name(&sloppy), Some(tier));
    }
    assert_eq!(Tier::from_name("expert"), None);
    assert_eq!(Tier::from_name(""), None);

    std::fs::remove_file(&path).ok();
}

#[test]
fn sloppy_casing_is_normalised_at_load() {
    let toml = "\
[[questions]]
question = \"First question?\"
answers = [\"one\", \"two\", \"three\", \"four\"]
correct_answer = \"b\"
level = \" Easy \"
lifeline_fifty_fifty_hide = [\"a\", \"d\"]
lifeline_call_answer = \"call a friend\"
lifeline_audience_answer = \"The audience has voted: a: 96% b: 1% c: 1% d: 2%\"
";
    let path = write_temp("sloppy.toml", toml);
    let questions = load_questions_from_path(&path).expect("the sloppy file must load");
    let question = &questions[0];

    assert_eq!(
        question.correct_answer, 'B',
        "a lower-case correct answer is normalised"
    );
    assert_eq!(question.correct_index(), 1);
    assert_eq!(
        question.lifeline_fifty_fifty_hide,
        ['A', 'D'],
        "lower-case 50/50 letters are normalised"
    );
    assert_eq!(
        question.level.as_deref(),
        Some("easy"),
        "the level is trimmed and lower-cased"
    );
    assert_eq!(question.tier(), Some(Tier::Easy));
    // The audience entries display with upper-case letters.
    assert_eq!(
        format_audience_answer(&question.lifeline_audience_answer),
        "The audience has voted:\nA: 96%\nB: 1%\nC: 1%\nD: 2%"
    );

    std::fs::remove_file(&path).ok();
}

#[test]
fn an_unknown_level_is_rejected_with_the_question_number() {
    let toml = VALID_TOML.replace(
        "money_earned_if_answered = \"£1\"",
        "money_earned_if_answered = \"£1\"\nlevel = \"expert\"",
    );
    let errors = collect_questions_errors(&toml);
    assert_eq!(
        errors,
        ["question 1: the level \"expert\" is not one of easy, medium, hard or genius"]
    );
}

#[test]
fn a_tiered_pool_draws_the_ladder_blocks_in_order() {
    let pool = tiered_pool(
        &[
            (Some("easy"), 8),
            (Some("medium"), 8),
            (Some("hard"), 8),
            (Some("genius"), 6),
        ],
        "block",
    );
    let (picked, _) = draw_tiered_game_questions(&pool, &std::collections::HashSet::new());
    assert_eq!(picked.len(), GAME_QUESTION_COUNT);
    let tiers: Vec<&str> = picked
        .iter()
        .map(|question| question.level.as_deref().expect("all levelled"))
        .collect();
    assert_eq!(
        tiers,
        [
            "easy", "easy", "easy", "easy", "medium", "medium", "medium", "medium", "hard", "hard",
            "hard", "hard", "genius", "genius", "genius"
        ],
        "the blocks must sit at their ladder rungs"
    );
    // No duplicates, all from the pool.
    let names: std::collections::HashSet<&str> = picked
        .iter()
        .map(|question| question.question.as_str())
        .collect();
    assert_eq!(names.len(), GAME_QUESTION_COUNT);
    // Repeated draws vary the order within the blocks.
    let mut orders = std::collections::HashSet::new();
    for _ in 0..10 {
        let (again, _) = draw_tiered_game_questions(&pool, &std::collections::HashSet::new());
        orders.insert(
            again
                .iter()
                .map(|question| question.question.clone())
                .collect::<Vec<_>>(),
        );
    }
    assert!(orders.len() > 1, "the block orders never vary");
}

#[test]
fn an_unlevelled_pool_keeps_the_uniform_draw() {
    let mut pool: Vec<Question> = embedded_questions()[..20].to_vec();
    for question in &mut pool {
        question.level = None;
    }
    let (first, history) = draw_for_game(&pool, &std::collections::HashSet::new());
    assert_eq!(first.len(), GAME_QUESTION_COUNT);

    // The next game plays the five unseen questions and tops up, the
    // uniform cycle's signature.
    let first_names: std::collections::HashSet<&str> = first
        .iter()
        .map(|question| question.question.as_str())
        .collect();
    let (second, _) = draw_for_game(&pool, &history);
    let unseen: std::collections::HashSet<&str> = pool
        .iter()
        .map(|question| question.question.as_str())
        .filter(|name| !first_names.contains(name))
        .collect();
    assert_eq!(unseen.len(), 5);
    assert!(
        second
            .iter()
            .all(|question| unseen.contains(question.question.as_str())
                || first_names.contains(question.question.as_str())),
        "the top-up game must draw from the seen and unseen questions only"
    );
    assert!(
        unseen
            .iter()
            .all(|name| second.iter().any(|question| question.question == *name)),
        "the top-up game skips an unseen question"
    );

    // One levelled question switches the pool to the tiered draw: the
    // easy block takes it first.
    pool[0].level = Some("easy".to_owned());
    let (tiered, _) = draw_for_game(&pool, &std::collections::HashSet::new());
    let easy_count = tiered[..4]
        .iter()
        .filter(|question| question.tier() == Some(Tier::Easy))
        .count();
    assert_eq!(easy_count, 1, "the lone easy question opens the game");
    assert_eq!(tiered.len(), GAME_QUESTION_COUNT);
}

#[test]
fn a_mixed_pool_uses_unlevelled_questions_to_fill_shortfalls() {
    // 4/4/4/3 plus five unlevelled: the first game fills every block
    // from its own tier and leaves the unlevelled ones alone.
    let pool = tiered_pool(
        &[
            (Some("easy"), 4),
            (Some("medium"), 4),
            (Some("hard"), 4),
            (Some("genius"), 3),
            (None, 5),
        ],
        "mixed",
    );
    let (first, history) = draw_tiered_game_questions(&pool, &std::collections::HashSet::new());
    assert!(
        first.iter().all(|question| question.tier().is_some()),
        "the first game must not spend the unlevelled questions"
    );

    // The second game's easy block runs out of easy questions and
    // takes four unlevelled ones; the medium block takes the last
    // unlevelled one, then repeats its own tier. Hard and genius
    // restart on their own questions too.
    let (second, next) = draw_tiered_game_questions(&pool, &history);
    let names: std::collections::HashSet<&str> = second
        .iter()
        .map(|question| question.question.as_str())
        .collect();
    assert_eq!(names.len(), GAME_QUESTION_COUNT, "no in-game repeats");
    let unlevelled_count = second
        .iter()
        .filter(|question| question.tier().is_none())
        .count();
    assert_eq!(unlevelled_count, 5, "every unlevelled question plays");
    let block_tiers = |from: usize, to: usize| -> Vec<Option<Tier>> {
        second[from..to]
            .iter()
            .map(|question| question.tier())
            .collect::<Vec<_>>()
    };
    assert!(
        block_tiers(0, 4).iter().all(|tier| tier.is_none()),
        "the easy block is filled with unlevelled questions"
    );
    let medium_block = block_tiers(4, 8);
    assert_eq!(
        medium_block.iter().filter(|tier| tier.is_none()).count(),
        1,
        "the medium block takes the last unlevelled question"
    );
    assert_eq!(
        medium_block
            .iter()
            .filter(|tier| **tier == Some(Tier::Medium))
            .count(),
        3,
        "the medium block fills the rest with its own tier"
    );
    assert!(
        block_tiers(8, 12)
            .iter()
            .all(|tier| *tier == Some(Tier::Hard)),
        "the hard block repeats its own tier"
    );
    assert!(
        block_tiers(12, 15)
            .iter()
            .all(|tier| *tier == Some(Tier::Genius)),
        "the genius block repeats its own tier"
    );
    assert_eq!(next.len(), 19, "every played question lands in the history");
}

#[test]
fn a_tier_running_short_restarts_only_its_own_cycle() {
    let pool = tiered_pool(
        &[
            (Some("easy"), 8),
            (Some("medium"), 4),
            (Some("hard"), 4),
            (Some("genius"), 3),
        ],
        "short",
    );
    let (first, history) = draw_tiered_game_questions(&pool, &std::collections::HashSet::new());
    let (second, next) = draw_tiered_game_questions(&pool, &history);

    // The easy tier still has unseen questions, so the second game's
    // easy block is fresh; the other tiers restart on their own.
    fn tier_texts(picked: &[Question], tier: Tier) -> std::collections::HashSet<&str> {
        picked
            .iter()
            .filter(|question| question.tier() == Some(tier))
            .map(|question| question.question.as_str())
            .collect()
    }
    assert!(
        tier_texts(&first, Tier::Easy).is_disjoint(&tier_texts(&second, Tier::Easy)),
        "easy questions repeated while unseen ones remained"
    );
    assert_eq!(
        tier_texts(&first, Tier::Medium),
        tier_texts(&second, Tier::Medium),
        "the medium block must repeat its own tier"
    );
    // A restarted tier's history holds only this game's picks.
    let history_tiers = |tier: Tier| {
        pool.iter()
            .filter(|question| question.tier() == Some(tier))
            .filter(|question| next.contains(&question.question))
            .count()
    };
    assert_eq!(history_tiers(Tier::Easy), 8);
    assert_eq!(
        history_tiers(Tier::Medium),
        4,
        "the restart cleared the old picks"
    );
    assert_eq!(history_tiers(Tier::Hard), 4);
    assert_eq!(history_tiers(Tier::Genius), 3);
}

#[test]
fn the_tiered_cycle_plays_six_full_games_before_repeating() {
    let bank = embedded_questions();
    let mut history = std::collections::HashSet::new();
    let mut games: Vec<Vec<String>> = Vec::new();
    let mut six_game_history = std::collections::HashSet::new();
    let block_tiers = [
        "easy", "easy", "easy", "easy", "medium", "medium", "medium", "medium", "hard", "hard",
        "hard", "hard", "genius", "genius", "genius",
    ];

    for game in 0..12 {
        let (picked, next) = draw_tiered_game_questions(bank, &history);
        assert_eq!(picked.len(), GAME_QUESTION_COUNT);
        let tiers: Vec<&str> = picked
            .iter()
            .map(|question| question.tier().expect("bundled").name())
            .collect();
        assert_eq!(
            tiers,
            block_tiers,
            "game {} does not play the 4/4/4/3 blocks",
            game + 1
        );
        let names: Vec<String> = picked
            .iter()
            .map(|question| question.question.clone())
            .collect();
        if game < 6 {
            for earlier in &games {
                assert!(
                    earlier.iter().all(|name| !names.contains(name)),
                    "a question repeated within the first six games"
                );
            }
        }
        history = next;
        games.push(names);
        if game == 5 {
            six_game_history = history.clone();
        }
    }

    // Six games play 90 distinct questions: all 66 medium, hard and
    // genius ones plus 24 of the 90 easy.
    let seen: std::collections::HashSet<&str> =
        games[..6].iter().flatten().map(String::as_str).collect();
    assert_eq!(seen.len(), 90, "the first six games repeat a question");
    assert_eq!(
        six_game_history.len(),
        90,
        "the history after six games is the six-game window"
    );

    // Games 7-12 restart each of the smaller tiers: their blocks stay
    // their own tiers (never borrowed easy), and the medium, hard and
    // genius blocks are disjoint across the second cycle.
    for tier in [Tier::Medium, Tier::Hard, Tier::Genius] {
        let mut second_cycle: Vec<String> = Vec::new();
        for names in &games[6..] {
            for (index, name) in names.iter().enumerate() {
                let tier_of_name = bank
                    .iter()
                    .find(|question| &question.question == name)
                    .expect("picked from the bank")
                    .tier()
                    .expect("bundled");
                let expected = Tier::from_name(block_tiers[index]).expect("known");
                assert_eq!(
                    tier_of_name,
                    expected,
                    "game 7+ leaks another tier into the {} block",
                    expected.name()
                );
                if tier_of_name == tier {
                    second_cycle.push(name.clone());
                }
            }
        }
        let distinct: std::collections::HashSet<&str> =
            second_cycle.iter().map(String::as_str).collect();
        assert_eq!(
            distinct.len(),
            second_cycle.len(),
            "the {} tier repeated within its second cycle",
            tier.name()
        );
    }
}

#[test]
fn a_small_levelled_pool_plays_in_full_in_tier_block_order() {
    let pool = tiered_pool(
        &[
            (Some("easy"), 3),
            (Some("medium"), 2),
            (Some("hard"), 1),
            (Some("genius"), 2),
            (None, 1),
        ],
        "small",
    );
    assert!(pool.len() <= GAME_QUESTION_COUNT);

    let (picked, history) = draw_tiered_game_questions(&pool, &std::collections::HashSet::new());
    assert_eq!(picked.len(), pool.len(), "a small pool plays in full");
    let tiers: Vec<Option<Tier>> = picked.iter().map(|question| question.tier()).collect();
    assert_eq!(
        tiers,
        vec![
            Some(Tier::Easy),
            Some(Tier::Easy),
            Some(Tier::Easy),
            Some(Tier::Medium),
            Some(Tier::Medium),
            Some(Tier::Hard),
            Some(Tier::Genius),
            Some(Tier::Genius),
            None,
        ],
        "the full pool plays in tier blocks, unlevelled last"
    );
    assert_eq!(history.len(), pool.len(), "the history is the pool");

    // Every game plays the same full set, like the uniform small
    // bank.
    let (second, _) = draw_tiered_game_questions(&pool, &history);
    assert_eq!(
        sorted_names(&second),
        sorted_names(&picked),
        "the small bank must play in full"
    );
}

#[test]
fn a_missing_tier_borrows_unseen_other_tier_questions() {
    let pool = tiered_pool(
        &[(Some("easy"), 20), (Some("medium"), 4), (Some("hard"), 4)],
        "missing",
    );
    let (picked, history) = draw_tiered_game_questions(&pool, &std::collections::HashSet::new());
    assert_eq!(picked.len(), GAME_QUESTION_COUNT);
    // The genius block has no genius, no unlevelled and no genius
    // seen to restart from: it borrows unseen easy questions.
    assert!(
        picked[12..15]
            .iter()
            .all(|question| question.tier() == Some(Tier::Easy)),
        "the genius block must borrow another tier's unseen questions"
    );
    let names: std::collections::HashSet<&str> = picked
        .iter()
        .map(|question| question.question.as_str())
        .collect();
    assert_eq!(names.len(), GAME_QUESTION_COUNT, "no in-game repeats");
    assert_eq!(history.len(), GAME_QUESTION_COUNT);
}

/// When fewer than a game's worth of unseen questions remain, they
/// all play and the rest of the game tops up from the whole bank:
/// that game starts the new cycle.
#[test]
fn the_top_up_plays_every_unseen_question() {
    let bank = &embedded_questions()[..20];

    let (first, history) =
        draw_game_questions(bank, GAME_QUESTION_COUNT, &std::collections::HashSet::new());
    let first_names: std::collections::HashSet<&str> = first
        .iter()
        .map(|question| question.question.as_str())
        .collect();
    assert_eq!(first_names.len(), GAME_QUESTION_COUNT);

    // Five of the twenty remain unseen; the next game must play them
    // all and top the remaining ten up from the played fifteen.
    let (second, next) = draw_game_questions(bank, GAME_QUESTION_COUNT, &history);
    let unseen: std::collections::HashSet<&str> = bank
        .iter()
        .map(|question| question.question.as_str())
        .filter(|name| !first_names.contains(name))
        .collect();
    assert_eq!(unseen.len(), 5);
    let second_names: std::collections::HashSet<&str> = second
        .iter()
        .map(|question| question.question.as_str())
        .collect();
    assert_eq!(second.len(), GAME_QUESTION_COUNT);
    for name in &unseen {
        assert!(
            second_names.contains(name),
            "the top-up game skips an unseen question"
        );
    }

    // The new cycle starts from the top-up game's questions.
    assert_eq!(next.len(), GAME_QUESTION_COUNT);
    assert_eq!(
        next,
        second_names
            .iter()
            .map(|name| name.to_string())
            .collect::<std::collections::HashSet<String>>()
    );
}

/// A bank of 15 or fewer plays in full every game, whatever the
/// history says: there is no wider selection to cycle through.
#[test]
fn a_small_bank_plays_in_full_every_game() {
    let bank = &embedded_questions()[..4];

    let (first, history) =
        draw_game_questions(bank, GAME_QUESTION_COUNT, &std::collections::HashSet::new());
    assert_eq!(first.len(), 4);
    assert_eq!(history.len(), 4, "the small bank's history is the bank");

    let (second, _) = draw_game_questions(bank, GAME_QUESTION_COUNT, &history);
    assert_eq!(
        sorted_names(&second),
        sorted_names(&first),
        "the small bank must play in full"
    );
}

/// History entries naming questions an import removed are forgotten:
/// they cannot block anything, and they do not leak back into the
/// saved history.
#[test]
fn history_entries_for_removed_questions_are_forgotten() {
    let bank = embedded_questions();
    let mut history: std::collections::HashSet<String> = bank[..14]
        .iter()
        .map(|question| question.question.clone())
        .collect();
    history.insert("a question the old bank had".to_owned());

    let (_, next) = draw_game_questions(bank, GAME_QUESTION_COUNT, &history);

    assert!(
        !next.contains("a question the old bank had"),
        "the stale history entry survived"
    );
    assert_eq!(
        next.len(),
        GAME_QUESTION_COUNT + 14,
        "the played questions stayed in the history"
    );
}

/// The history file round-trips: what is saved is what loads, and a
/// malformed file is an error the game can fall back from.
#[test]
fn play_history_round_trips_through_toml() {
    let path = temp_file("play-history.toml");
    let history: std::collections::HashSet<String> = ["First question?", "Second question?"]
        .map(str::to_owned)
        .into();

    save_play_history_to(&path, &history).expect("saving the history failed");
    assert_eq!(load_play_history_from(&path), Ok(history));

    std::fs::write(&path, "not toml at all").expect("writing the scratch file failed");
    assert!(load_play_history_from(&path).is_err());
    let _ = std::fs::remove_file(&path);
}

/// Every text field has a length cap: exactly at the limit everything
/// validates, one character more names the field and the limit.
#[test]
fn length_caps_pass_at_the_limit() {
    let mut question = embedded_questions()[0].clone();
    question.question = "q".repeat(406);
    question.answers[2] = "a".repeat(38);
    question.lifeline_call_answer = "c".repeat(120);
    question.lifeline_audience_answer = format!("{} A: 1% B: 2% C: 3% D: 4%", "x".repeat(96));
    assert!(question.validate().is_ok(), "the limits should pass");
}

#[test]
fn length_caps_reject_one_char_over() {
    let base = embedded_questions()[0].clone();

    let mut question = base.clone();
    question.question = "q".repeat(407);
    assert_eq!(
        question.validate().unwrap_err(),
        "the question text is longer than 406 characters"
    );

    let mut question = base.clone();
    question.answers[2] = "a".repeat(39);
    assert_eq!(
        question.validate().unwrap_err(),
        "answer C is longer than 38 characters in its script"
    );

    let mut question = base.clone();
    question.lifeline_call_answer = "c".repeat(121);
    assert_eq!(
        question.validate().unwrap_err(),
        "the call lifeline text is longer than 120 characters"
    );

    let mut question = base.clone();
    question.lifeline_audience_answer = format!("{} A: 1% B: 2% C: 3% D: 4%", "x".repeat(97));
    assert_eq!(
        question.validate().unwrap_err(),
        "the audience lifeline text is longer than 120 characters"
    );
}

/// The answer cap follows the script: the CJK and Arabic-script
/// glyphs are wider, so their answers cap lower (the probe in
/// `examples/non_latin_board_probe.rs` measured the fit). Exactly at
/// the cap everything validates.
#[test]
fn answer_caps_follow_the_script() {
    let base = embedded_questions()[0].clone();

    // Chinese and Japanese cap at 20 characters.
    let mut question = base.clone();
    question.answers[0] = "界".repeat(20);
    question.answers[1] = "あ".repeat(20);
    assert!(question.validate().is_ok(), "20 CJK characters fit");
    question.answers[0] = "界".repeat(21);
    assert_eq!(
        question.validate().unwrap_err(),
        "answer A is longer than 20 characters in its script"
    );
    let mut question = base.clone();
    question.answers[0] = "あ".repeat(21);
    assert_eq!(
        question.validate().unwrap_err(),
        "answer A is longer than 20 characters in its script"
    );

    // Arabic-script languages (Arabic, Farsi) cap at 32.
    let mut question = base.clone();
    question.answers[0] = "اللغة".repeat(6) + "ال"; // 32 characters
    assert!(question.validate().is_ok(), "32 Arabic characters fit");
    question.answers[0] = "اللغة".repeat(6) + "الل"; // 33 characters
    assert_eq!(
        question.validate().unwrap_err(),
        "answer A is longer than 32 characters in its script"
    );

    // A mixed answer caps at its widest script.
    let mut question = base.clone();
    question.answers[0] = format!("{}界", "a".repeat(19)); // 20 chars, one CJK
    assert!(question.validate().is_ok(), "a mixed answer fits its cap");
    question.answers[0] = format!("{}界", "a".repeat(20)); // 21 chars, one CJK
    assert_eq!(
        question.validate().unwrap_err(),
        "answer A is longer than 20 characters in its script"
    );
}

/// The audience answer follows the show's format: a header and four
/// numbered A-D entries, written on one line or with `\n` - both work.
#[test]
fn audience_answer_requires_four_numbered_entries() {
    let mut question = embedded_questions()[0].clone();

    // A plain sentence is rejected: the first missing letter is named.
    question.lifeline_audience_answer = "ask the audience".to_owned();
    assert_eq!(
        question.validate().unwrap_err(),
        "the audience answer has no A entry with a number (write A: 96% B: 1% C: 1% D: 2%)"
    );

    // Three entries are not enough.
    question.lifeline_audience_answer = "A: 1% B: 2% C: 3%".to_owned();
    assert_eq!(
        question.validate().unwrap_err(),
        "the audience answer has no D entry with a number (write A: 96% B: 1% C: 1% D: 2%)"
    );

    // An entry without a number does not count.
    question.lifeline_audience_answer = "A: many B: 1% C: 1% D: 1%".to_owned();
    assert!(question.validate().is_err());

    // Percent signs alone are not entries either.
    for junk in ["%", "%40", "A: %40 B: 1% C: 1% D: 1%"] {
        question.lifeline_audience_answer = junk.to_owned();
        let error = question
            .validate()
            .expect_err("a percent-only answer must not validate");
        assert!(
            error.contains("no A entry"),
            "{junk}: expected a missing-entry error, got: {error}"
        );
    }

    // The one-line and the legacy forms both pass.
    question.lifeline_audience_answer =
        "The audience has voted: A: 96% B: 1% C: 1% D: 2%".to_owned();
    assert!(question.validate().is_ok());
    question.lifeline_audience_answer =
        "The audience has voted:\nA: 96%\nB: 1%\nC: 1%\nD: 2%".to_owned();
    assert!(question.validate().is_ok());
}

#[test]
fn format_audience_answer_splits_entries_into_lines() {
    // The legacy form comes out unchanged.
    let legacy = "The audience has voted:\nA: 96%\nB: 1%\nC: 1%\nD: 2%";
    assert_eq!(format_audience_answer(legacy), legacy);

    // The one-line form is split, with stray spaces trimmed.
    assert_eq!(
        format_audience_answer("The audience has voted: A: 96%  B: 1% C: 1% D: 2%"),
        "The audience has voted:\nA: 96%\nB: 1%\nC: 1%\nD: 2%"
    );

    // A plain text stays as written.
    assert_eq!(
        format_audience_answer("ask the audience"),
        "ask the audience"
    );
}

#[test]
fn collect_questions_errors_reports_every_problem() {
    assert!(collect_questions_errors(VALID_TOML).is_empty());

    let mut invalid = VALID_TOML.replace("correct_answer = \"B\"", "correct_answer = \"E\"");
    invalid = invalid.replace("correct_answer = \"C\"", "correct_answer = \"F\"");
    let errors = collect_questions_errors(&invalid);
    assert_eq!(errors.len(), 2);
    // Questions are numbered from one: that is what people expect.
    assert!(errors[0].starts_with("question 1: "));
    assert!(errors[1].starts_with("question 2: "));

    // A malformed file reports the TOML error alone; an empty set its
    // own message.
    assert_eq!(collect_questions_errors("[[questions").len(), 1);
    assert_eq!(collect_questions_errors("# nothing\n").len(), 1);

    // The single-error loader returns the first problem found.
    let path = write_temp("collect-errors.toml", &invalid);
    let first = load_questions_from_path(&path).expect_err("the invalid file must not load");
    assert_eq!(first, errors[0]);
    std::fs::remove_file(&path).ok();
}

#[test]
fn install_user_questions_at_writes_only_valid_files() {
    let path = temp_file("install.toml");

    // Invalid text never touches the disk.
    let bad = VALID_TOML.replace("correct_answer = \"B\"", "correct_answer = \"E\"");
    let errors =
        install_user_questions_at(&bad, &path).expect_err("the invalid file must not install");
    assert_eq!(errors.len(), 1);
    assert!(!path.exists(), "the invalid file was written anyway");
    assert!(!path.with_extension("tmp").exists());

    // A valid file is written exactly, atomically (no temp left).
    let count = install_user_questions_at(VALID_TOML, &path).expect("the valid file must install");
    assert_eq!(count, 2);
    assert_eq!(
        std::fs::read_to_string(&path).expect("the installed file must be readable"),
        VALID_TOML
    );
    assert!(
        !path.with_extension("tmp").exists(),
        "the temp file was left behind"
    );

    // A second install replaces the file.
    let replacement = VALID_TOML.replace("First question?", "Replaced question?");
    install_user_questions_at(&replacement, &path).expect("the replacement must install");
    assert_eq!(
        std::fs::read_to_string(&path).expect("the replaced file must be readable"),
        replacement
    );

    // A file where the parent is a file cannot install.
    let blocked = temp_file("blocked");
    std::fs::write(&blocked, "").expect("the blocked scratch file must be writable");
    let errors = install_user_questions_at(VALID_TOML, &blocked.join("questions.toml"))
        .expect_err("a blocked parent must not install");
    assert!(errors[0].contains("could not create"));

    // A target that is a directory cannot be replaced; no temp left.
    let dir = temp_file("dir");
    std::fs::create_dir_all(&dir).expect("the scratch dir must be creatable");
    let errors = install_user_questions_at(VALID_TOML, &dir)
        .expect_err("a directory target must not install");
    assert!(errors[0].contains("could not replace"));
    assert!(!dir.with_extension("tmp").exists());

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&path)
            .expect("the installed file must be inspectable")
            .permissions()
            .mode();
        assert_eq!(
            mode & 0o777,
            0o644,
            "the questions file is a plain data file"
        );
    }

    let _ = std::fs::remove_file(&blocked);
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_dir_all(&dir);
}
