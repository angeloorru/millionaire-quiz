//! Integration tests for the question data.

use who_wants_to_be_a_millionaire::questions::QUESTIONS;

#[test]
fn questions_are_consistent() {
    assert_eq!(QUESTIONS.len(), 10);

    for (index, question) in QUESTIONS.iter().enumerate() {
        let valid_letters = 'A'..='D';

        assert!(
            valid_letters.contains(&question.correct_answer),
            "question {index} has an invalid correct answer"
        );

        let [first, second] = question.lifeline_fifty_fifty_hide;
        assert_ne!(
            first, second,
            "question {index}: 50/50 hides the same answer twice"
        );
        for hidden in [first, second] {
            assert!(
                valid_letters.contains(&hidden),
                "question {index}: 50/50 hides an invalid answer"
            );
            assert_ne!(
                hidden, question.correct_answer,
                "question {index}: 50/50 hides the correct answer"
            );
        }

        assert_eq!(question.answers.len(), 4);
        assert!(
            !question.question.is_empty(),
            "question {index} has no question text"
        );
        assert!(
            question.money_earned_if_answered.starts_with('£'),
            "question {index}: money does not start with '£'"
        );
    }

    assert_eq!(
        QUESTIONS.last().unwrap().money_earned_if_answered,
        "£1,000,000"
    );
}
