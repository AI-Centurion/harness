//! Splitting rules text into rules, and telling list rules from other lines.

use super::super::rule_list::{is_list_rule, split_rules};

#[test]
fn a_first_line_outside_a_list_stands_alone() {
    assert_eq!(split_rules("Intro.\n- One."), ["Intro.", "- One."]);
}

#[test]
fn an_unindented_line_of_text_continues_the_list_rule_before_it() {
    assert_eq!(split_rules("- One,\nwhich goes on.\n# Next"), ["- One,\nwhich goes on.", "# Next"]);
}

#[test]
fn list_items_start_with_a_marker_or_a_number_and_a_dot_or_parenthesis() {
    for rule in ["- One.", "* One.", "+ One.", "1. One.", "12) One."] {
        assert!(is_list_rule(rule), "{rule}");
    }
    for rule in [". Not numbered.", ") Not numbered.", "12 apples.", "-No space.", "# Heading"] {
        assert!(!is_list_rule(rule), "{rule}");
    }
}
