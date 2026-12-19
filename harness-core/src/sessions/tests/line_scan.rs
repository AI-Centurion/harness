use super::*;

#[test]
fn lines_read_back_cross_the_reads_they_are_read_in() {
    let dir = fresh_dir("lines-back");
    let path = dir.join("t.jsonl");
    // Lines longer than a read, so each read ends inside one.
    let long = |c: char| c.to_string().repeat(BACK_CHUNK as usize + 10);
    std::fs::write(&path, format!("{}\n{}\nhalf", long('a'), long('b'))).unwrap();
    let mut file = std::fs::File::open(&path).unwrap();
    let len = file.metadata().unwrap().len();
    let got: Vec<(u64, Vec<u8>)> = LinesBack::new(&mut file, len).collect();
    std::fs::remove_dir_all(&dir).unwrap();
    let line = BACK_CHUNK + 11;
    assert_eq!(
        got,
        [
            (2 * line, b"half".to_vec()),
            (line, long('b').into_bytes()),
            (0, long('a').into_bytes())
        ]
    );
}

#[test]
fn lines_back_from_past_the_end_of_a_file_are_none() {
    // A transcript cut short after its length was read.
    let dir = fresh_dir("lines-back-past");
    let path = dir.join("t.jsonl");
    std::fs::write(&path, "one\ntwo\n").unwrap();
    let mut file = std::fs::File::open(&path).unwrap();
    let got: Vec<(u64, Vec<u8>)> = LinesBack::new(&mut file, 100).collect();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(got, []);
}

#[test]
fn lines_from_past_the_end_of_a_file_are_none() {
    let dir = fresh_dir("lines-from");
    let path = dir.join("t.jsonl");
    std::fs::write(&path, "one\ntwo\n").unwrap();
    let mut file = std::fs::File::open(&path).unwrap();
    let got: Vec<Vec<u8>> = lines_from(&mut file, 4).collect();
    let past: Vec<Vec<u8>> = lines_from(&mut file, 100).collect();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!((got, past), (vec![b"two".to_vec()], vec![]));
}

#[test]
fn finding_records_skips_lines_that_are_not_json_and_records_without_the_id() {
    let lines = [
        "not json t1".as_bytes().to_vec(),
        result("r0", "t1x").to_string().into_bytes(),
        result("r1", "t1").to_string().into_bytes(),
    ];
    let got = find_records(
        lines.into_iter(),
        HashSet::from(["t1".to_string()]),
        result_id,
    );
    assert_eq!(got, [result("r1", "t1")]);
}
