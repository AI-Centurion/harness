//! Which descriptions hold a question for the user that is still open.

use super::super::open_question::has_open_question;

#[test]
fn a_question_heading_with_text_under_it_is_open() {
    for open in [
        "## Question for the user\nWhich colour?",
        "Intro\n\n# QUESTIONS FOR you\n\n  Which one?\n## Next",
        "###### Question for Will\n- a or b",
        "```\ncode\n```\n## Question for you\nStill?",
    ] {
        assert!(has_open_question(open), "{open}");
    }
}

#[test]
fn a_question_heading_without_text_or_in_a_fence_is_not_open() {
    for closed in [
        "",
        "Which colour?",
        "## Question for the user\n\n## Next\nText",
        "## Question for the user\n   \n",
        "## A question for the user\nWhich?",
        "## Answered\nText\n## Questions\nWhich?",
        "```\n## Question for you\nWhich?\n```",
        "####### Question for you\nWhich?",
        "##Question for you\nWhich?",
        "## Question for you\n#\nWhich?",
    ] {
        assert!(!has_open_question(closed), "{closed}");
    }
}
