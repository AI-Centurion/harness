use super::*;

// Expected outputs are what the TypeScript `span`, `tokens`, `timesLine` and `usageLine` gave for the same input.
#[test]
fn span_reads_as_the_largest_units() {
    let cases = [
        (0.0, "0 s"),
        (0.4, "0 s"),
        (40.0, "40 s"),
        (59.6, "60 s"),
        (89.0, "1 min"),
        (720.0, "12 min"),
        (3600.0, "1 h"),
        (3629.0, "1 h"),
        (3631.0, "1 h 1 min"),
        (11100.0, "3 h 5 min"),
        (86370.0, "1 d"),
        (86400.0, "1 d"),
        (183600.0, "2 d 3 h"),
        (185000.0, "2 d 3 h"),
    ];
    for (s, want) in cases {
        assert_eq!(span(s), want, "{s}");
    }
}

#[test]
fn tokens_read_as_short_numbers_and_ties_round_up() {
    let cases = [
        (0, "0"),
        (950, "950"),
        (999, "999"),
        (1000, "1k"),
        (1499, "1k"),
        (1500, "2k"),
        (12345, "12k"),
        (999499, "999k"),
        (999500, "1000k"),
        (1000000, "1.0M"),
        (1150000, "1.1M"),
        (1250000, "1.3M"),
        (1750000, "1.8M"),
        (3449999, "3.4M"),
        (3450000, "3.5M"),
    ];
    for (n, want) in cases {
        assert_eq!(tokens(n), want, "{n}");
    }
}

fn sample_times() -> (Times, Times) {
    let touches = |t: &[(&str, i64)]| t.iter().map(|(k, n)| (k.to_string(), *n)).collect();
    let a = Times {
        total: 7300.0,
        queued: 90.0,
        working: 1800.0,
        waiting: 400.0,
        questions: vec![30.0, 600.0],
        conflict: 120.0,
        checks: 900.0,
        checks_runs: 2,
        checks_failed: 1,
        fixing: 300.0,
        touches: touches(&[("add", 1), ("merge", 1)]),
    };
    let b = Times {
        total: 3000.0,
        working: 2000.0,
        questions: vec![45.0],
        checks: 200.0,
        checks_runs: 1,
        touches: touches(&[("add", 2), ("answer", 1)]),
        ..Times::default()
    };
    (a, b)
}

#[test]
fn times_line_lists_the_parts_that_are_not_zero() {
    let (a, b) = sample_times();
    assert_eq!(times_line(&Times::default()), "total 0 s");
    assert_eq!(
        times_line(&a),
        "total 2 h 2 min · queued 2 min · working 30 min · waiting for you 7 min · 2 questions (30 s, 10 min) · in conflict 2 min · checks 15 min over 2 runs, 1 failed · fixing checks 5 min · your actions: add 1, merge 1"
    );
    assert_eq!(times_line(&b), "total 50 min · working 33 min · 1 question (45 s) · checks 3 min over 1 run · your actions: add 2, answer 1");
    // The TypeScript listed a group's actions in the order first seen ("add 3, merge 1, answer 1"); here they are sorted, as on each item.
    assert_eq!(
        times_line(&sum_times([a, b].iter())),
        "total 2 h 52 min · queued 2 min · working 1 h 3 min · waiting for you 7 min · 3 questions (30 s, 10 min, 45 s) · in conflict 2 min · checks 18 min over 3 runs, 1 failed · fixing checks 5 min · your actions: add 3, answer 1, merge 1"
    );
}

#[test]
fn usage_line_is_empty_without_sessions_and_sums_over_a_group() {
    let u1 = ItemUsage {
        models: vec!["opus".into()],
        input: 950,
        output: 12345,
        cache_read: 3450000,
        cache_write: 1250000,
        agent_secs: 1500.0,
        sessions: 1,
    };
    let u2 = ItemUsage {
        models: vec!["fable".into(), "opus".into()],
        input: 100,
        output: 400,
        agent_secs: 200.0,
        sessions: 2,
        ..ItemUsage::default()
    };
    let u3 = ItemUsage {
        agent_secs: 10.0,
        sessions: 1,
        ..ItemUsage::default()
    };
    assert_eq!(usage_line(&ItemUsage::default()), "");
    assert_eq!(usage_line(&u1), "opus · agent 25 min over 1 session · tokens in 950, out 12k, cache read 3.5M, cache write 1.3M");
    assert_eq!(usage_line(&u2), "fable, opus · agent 3 min over 2 sessions · tokens in 100, out 400, cache read 0, cache write 0");
    assert_eq!(
        usage_line(&u3),
        "agent 10 s over 1 session · tokens in 0, out 0, cache read 0, cache write 0"
    );
    let sum = sum_usage([u1, u2, ItemUsage::default()].iter());
    assert_eq!(usage_line(&sum), "opus, fable · agent 28 min over 3 sessions · tokens in 1k, out 13k, cache read 3.5M, cache write 1.3M");
}
