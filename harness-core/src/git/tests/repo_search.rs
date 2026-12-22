use super::*;

fn rank(query: &str, repos: &[&str]) -> Vec<String> {
    rank_repos(query, repos.iter().map(|r| r.to_string()).collect())
}

#[test]
fn rank_repos_orders_by_tier() {
    let repos = [
        "acme/widgets",
        "acme/harness-ui",
        "will/my-harness",
        "will/hxarxnxexsxs",
        "will/harnes",
        "will/other",
    ];
    // Name prefix, then owner/name substring, then letters in order, then a typo.
    assert_eq!(
        rank("harness", &repos),
        [
            "acme/harness-ui",
            "will/my-harness",
            "will/hxarxnxexsxs",
            "will/harnes"
        ]
    );
}

#[test]
fn rank_repos_ignores_case_and_matches_the_owner() {
    assert_eq!(
        rank("ACME/W", &["will/x", "Acme/Widgets"]),
        ["Acme/Widgets"]
    );
    assert_eq!(rank("acme", &["will/x", "acme/x"]), ["acme/x"]);
}

#[test]
fn rank_repos_typo_thresholds() {
    // Under 3 letters: no typos.
    assert!(rank("xb", &["o/ab"]).is_empty());
    // 3 and 4 letters: one typo, not two.
    assert_eq!(rank("hxrn", &["o/harness"]), ["o/harness"]);
    assert!(rank("hxxn", &["o/harness"]).is_empty());
    // From 5 letters: two typos, not three.
    assert_eq!(rank("hxxness", &["o/harness"]), ["o/harness"]);
    assert!(rank("hxxxess", &["o/harness"]).is_empty());
}

#[test]
fn rank_repos_typo_allows_a_length_change_of_one() {
    // A dropped letter and an extra letter, each against the name cut a letter longer or shorter.
    assert_eq!(rank("hrness", &["o/harness"]), ["o/harness"]);
    assert_eq!(rank("hazrnesq", &["o/harness"]), ["o/harness"]);
}

#[test]
fn rank_repos_counts_a_swap_as_one_edit() {
    assert_eq!(edit_distance(&['a', 'b'], &['b', 'a']), 1);
    // "ahrn" is "harn" with its first two letters swapped: one edit, within a 4-letter query's one typo.
    assert_eq!(rank("ahrn", &["o/harness"]), ["o/harness"]);
}

#[test]
fn rank_repos_ties_keep_input_order() {
    assert_eq!(
        rank("a", &["o/ab", "o/aa", "o/ac"]),
        ["o/ab", "o/aa", "o/ac"]
    );
}

#[test]
fn rank_repos_handles_non_ascii() {
    assert_eq!(rank("élan", &["o/élanx", "o/ëlan"]), ["o/élanx", "o/ëlan"]);
    assert!(rank("日本語の", &["o/日本"]).is_empty());
}
