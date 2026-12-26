//! Which source each line of a request after trimming is labelled with.

use super::*;

fn sources() -> [SourceText; 2] {
    [("Rules", "one\nshared\ntwo\n"), ("Persona", "shared\nact\n")].map(|(name, text)| SourceText { name: name.into(), text: text.into() })
}

#[test]
fn a_line_is_labelled_by_its_words_and_one_in_several_sources_stays_with_the_part_it_is_in() {
    let lines = ["own\n", "one\n", "  shared \n", "act\n", "shared\n", "else\n"];
    assert_eq!(source_labels(&lines, &sources()), [CLAUDE_CODES_OWN, "Rules", "Rules", "Persona", "Persona", CLAUDE_CODES_OWN]);
}

#[test]
fn up_to_three_unknown_lines_inside_a_source_count_as_its_own() {
    let around = |unknown: &[&'static str]| [&["one"][..], unknown, &["two"]].concat();
    assert_eq!(source_labels(&around(&["a", "", "b", "c"]), &sources()), ["Rules"; 6]);
    let four = source_labels(&around(&["a", "b", "c", "d"]), &sources());
    assert_eq!(four, ["Rules", CLAUDE_CODES_OWN, CLAUDE_CODES_OWN, CLAUDE_CODES_OWN, CLAUDE_CODES_OWN, "Rules"]);
}

#[test]
fn unknown_lines_between_two_sources_are_claude_codes_own_but_a_blank_line_ends_the_part_before_it() {
    let lines = ["one", "", "tag", "act"];
    assert_eq!(source_labels(&lines, &sources()), ["Rules", "Rules", CLAUDE_CODES_OWN, "Persona"]);
}

#[test]
fn a_line_a_source_holds_twice_is_still_that_sources() {
    let sources = [("Rules", "same\nsame\n"), ("Persona", "same\n")].map(|(name, text)| SourceText { name: name.into(), text: text.into() });
    assert_eq!(source_labels(&["same", "same"], &sources), ["Rules", "Rules"]);
    assert_eq!(source_labels(&["same"], &sources[1..]), ["Persona"]);
}

#[test]
fn a_blank_line_before_every_part_is_claude_codes_own() {
    assert_eq!(source_labels(&["", "one"], &sources()), [CLAUDE_CODES_OWN, "Rules"]);
}
