use super::*;

#[test]
fn an_image_record_does_not_push_earlier_records_out_of_the_tail() {
    let dir = std::env::temp_dir().join(format!("harness-tail-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let small = |n: usize| serde_json::json!({"type": "user", "n": n}).to_string();
    let image =
        serde_json::json!({"type": "user", "n": 3, "data": "A".repeat(1024 * 1024)}).to_string();
    let text = [small(0), small(1), small(2), image, small(4)].join("\n") + "\n";
    let path = dir.join("t.jsonl");
    std::fs::write(&path, text).unwrap();
    let got = read_tail(&path).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(
        got.iter()
            .map(|v| v["n"].as_u64().unwrap())
            .collect::<Vec<_>>(),
        [0, 1, 2, 3, 4]
    );
}

#[test]
fn read_back_of_a_missing_file_is_none() {
    assert!(read_back(
        &std::env::temp_dir().join("harness-pin-no-such-back.jsonl"),
        |_| true
    )
    .is_none());
}

#[test]
fn read_back_widens_the_window_until_the_lines_hold_what_is_looked_for() {
    let dir = fresh_dir("read-back-found");
    let path = dir.join("t.jsonl");
    // 40 records of 20 KiB: 800 KiB, so the first window of 256 KiB holds only the newest dozen.
    let records: Vec<Value> = (0..40)
        .map(|n| serde_json::json!({"n": n, "pad": "x".repeat(20 * 1024)}))
        .collect();
    write_jsonl(&path, &records);
    let ns = |lines: Vec<Value>| {
        lines
            .iter()
            .map(|v| v["n"].as_u64().unwrap())
            .collect::<Vec<_>>()
    };
    let calls = std::cell::Cell::new(0);
    let tail = read_back(&path, |_| {
        calls.set(calls.get() + 1);
        true
    })
    .unwrap();
    assert_eq!(calls.get(), 1);
    // The first line of a window is cut off and left out.
    assert_eq!(ns(tail), (28..40).collect::<Vec<_>>());
    let sought = read_back(&path, |lines| lines.iter().any(|v| v["n"] == 5)).unwrap();
    assert_eq!(ns(sought), (0..40).collect::<Vec<_>>());
    let middle = read_back(&path, |lines| lines.iter().any(|v| v["n"] == 20)).unwrap();
    assert_eq!(ns(middle), (15..40).collect::<Vec<_>>());
    // Never found: the whole file, with the predicate not asked once the window starts at the beginning.
    let never = std::cell::Cell::new(0);
    let all = read_back(&path, |_| {
        never.set(never.get() + 1);
        false
    })
    .unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(ns(all).len(), 40);
    assert_eq!(never.get(), 2);
}

#[test]
fn read_back_counts_a_line_of_exactly_64_kib_as_big() {
    let dir = fresh_dir("read-back-big");
    let path = dir.join("t.jsonl");
    // 100 KiB of small records, one record serialised to exactly 64 KiB, then 150 KiB of small records.
    let small = |n: usize| serde_json::json!({"n": n, "pad": "y".repeat(4 * 1024)});
    let mut big = serde_json::json!({"n": 100, "pad": ""});
    let pad = 64 * 1024 - big.to_string().len();
    big["pad"] = "x".repeat(pad).into();
    assert_eq!(big.to_string().len(), 64 * 1024);
    let mut records: Vec<Value> = (0..25).map(small).collect();
    records.push(big);
    records.extend((25..62).map(small));
    write_jsonl(&path, &records);
    // The first window (256 KiB) holds the big line whole, but it does not count, so the window doubles to the start.
    let got = read_back(&path, |_| true).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(got.len(), 63);
}

#[test]
fn read_back_counts_only_the_conversations_turns() {
    let dir = fresh_dir("read-back-turns");
    let path = dir.join("t.jsonl");
    // 200 KiB of turns, then 300 KiB of records the log never shows: they do not count, so the window reaches the start.
    let turn = |n: usize, kind: &str| serde_json::json!({"type": kind, "n": n, "pad": "t".repeat(20 * 1024)});
    let other = |n: usize, kind: &str| serde_json::json!({"type": kind, "n": n, "pad": "o".repeat(20 * 1024)});
    let mut records: Vec<Value> = (0..10)
        .map(|n| turn(n, if n % 2 == 0 { "user" } else { "assistant" }))
        .collect();
    records.extend((10..25).map(|n| other(n, ["attachment", "api-request-blob", "system"][n % 3])));
    let mut summary = turn(25, "user");
    summary["isCompactSummary"] = true.into();
    records.push(summary);
    write_jsonl(&path, &records);
    let got = read_back(&path, |_| true).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(got.len(), 26);
}

#[test]
fn read_back_stops_at_16_mib() {
    let dir = fresh_dir("read-back-max");
    let path = dir.join("t.jsonl");
    // 17 MiB of 1 KiB records, so the window stops growing before it reaches the start.
    let line = |n: usize| {
        let head = format!("{{\"n\":{n},\"pad\":\"");
        format!("{head}{}\"}}\n", "x".repeat(1024 - head.len() - 3))
    };
    assert_eq!((line(0).len(), line(17_000).len()), (1024, 1024));
    let text: String = (0..17 * 1024).map(line).collect();
    std::fs::write(&path, text).unwrap();
    let got = read_back(&path, |_| false).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(got.len(), 16 * 1024);
    assert_eq!(got[0]["n"], 1024);
}
