use super::{next_name, rule, ADJECTIVES, ANIMALS};
use std::collections::HashSet;

fn set(names: &[&str]) -> HashSet<String> {
    names.iter().map(|n| n.to_string()).collect()
}

#[test]
fn next_name_starts_at_the_given_pair_and_wraps_past_the_last() {
    assert_eq!(next_name(&set(&[]), 0), "achy-adder");
    assert_eq!(next_name(&set(&[]), 1), "achy-ant");
    assert_eq!(next_name(&set(&[]), ANIMALS.len()), "airy-adder");
    let pairs = ADJECTIVES.len() * ANIMALS.len();
    assert_eq!(next_name(&set(&[]), pairs - 1), "zippy-zebu");
    assert_eq!(next_name(&set(&[]), pairs), "achy-adder");
}

#[test]
fn next_name_skips_used_names_and_wraps_to_find_one() {
    assert_eq!(next_name(&set(&["achy-adder", "achy-ant"]), 0), "achy-ape");
    let pairs = ADJECTIVES.len() * ANIMALS.len();
    assert_eq!(next_name(&set(&["zippy-zebu"]), pairs - 1), "achy-adder");
}

#[test]
fn once_every_pair_is_used_a_number_is_added() {
    let mut used: HashSet<String> = ADJECTIVES.iter().flat_map(|a| ANIMALS.iter().map(move |b| format!("{a}-{b}"))).collect();
    assert_eq!(used.len(), ADJECTIVES.len() * ANIMALS.len(), "every pair is a different name");
    assert_eq!(next_name(&used, 5), "achy-bass2");
    used.insert("achy-bass2".into());
    assert_eq!(next_name(&used, 5), "achy-bat2");
}

#[test]
fn rule_names_the_agent_its_trees_and_its_temporary_folder() {
    assert_eq!(rule("odd-yak"), "You are odd-yak. Only working trees ending in `-odd-yak` are yours: change files in no other. Put temporary files in `~/harness-harness/temporary/odd-yak`, not in `/tmp`: Harness deletes that folder in the night after your item is archived.");
}
