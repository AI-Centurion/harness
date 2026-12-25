use super::*;
use serde_json::json;

fn launch<'a>(model: &'a str, extra_folder: Option<&'a Path>, fallback_models: &'a [&'a str]) -> Launch<'a> {
    Launch {
        session: "s1",
        model,
        schema: "{}",
        tools: "Read",
        settings: "{\"a\":1}",
        system_prompt: "Be brief.",
        plugin_folder: Path::new("/plugin"),
        extra_folder,
        fallback_models,
    }
}

fn shared(model: &str) -> Vec<String> {
    let args = ["-p", "--session-id", "s1", "--model", model, "--output-format", "json", "--json-schema", "{}"];
    let args = args.into_iter().chain(["--tools", "Read", "--permission-mode", "dontAsk", "--settings", "{\"a\":1}"]);
    let args = args.chain(["--strict-mcp-config", "--disable-slash-commands", "--exclude-dynamic-system-prompt-sections"]);
    args.chain(["--append-system-prompt", "Be brief.", "--plugin-dir", "/plugin"]).map(String::from).collect()
}

fn strings(args: Vec<OsString>) -> Vec<String> {
    args.into_iter().map(|a| a.into_string().unwrap()).collect()
}

#[test]
fn the_mapper_and_the_judge_are_launched_with_the_shared_arguments_alone() {
    assert_eq!(strings(arguments(&launch("haiku", None, &[]))), shared("haiku"));
    assert_eq!(strings(arguments(&launch("fable", None, &[]))), shared("fable"));
}

#[test]
fn the_triager_also_gets_its_attachments_folder_and_the_models_below_its_own() {
    let attachments = Path::new("/data/attachments");
    let mut last_model = shared("haiku");
    last_model.extend(["--add-dir".into(), "/data/attachments".into()]);
    assert_eq!(strings(arguments(&launch("haiku", Some(attachments), &[]))), last_model);
    let mut with_fallback = shared("opus");
    with_fallback.extend(["--add-dir", "/data/attachments", "--fallback-model", "sonnet,haiku"].map(String::from));
    assert_eq!(strings(arguments(&launch("opus", Some(attachments), &["sonnet", "haiku"]))), with_fallback);
}

#[test]
fn a_good_answer_is_its_structured_output() {
    let out = br#"{"is_error":false,"result":"","structured_output":{"yes":true}}"#;
    assert_eq!(read_answer(out, b"", "no answer", "no verdict").unwrap(), json!({ "yes": true }));
}

#[test]
fn an_error_answer_gives_its_result_text_or_else_the_callers_sentence() {
    let failed = br#"{"is_error":true,"result":"Out of credits","structured_output":{"yes":true}}"#;
    assert_eq!(read_answer(failed, b"", "no answer", "no verdict").unwrap_err(), "Out of credits");
    let silent = br#"{"is_error":true,"result":""}"#;
    assert_eq!(read_answer(silent, b"", "no answer", "no verdict").unwrap_err(), "no verdict");
    let no_output = br#"{"is_error":false,"result":"I could not decide."}"#;
    assert_eq!(read_answer(no_output, b"", "no answer", "no verdict").unwrap_err(), "I could not decide.");
}

#[test]
fn output_that_is_not_json_gives_the_last_line_of_stderr_or_else_the_callers_sentence() {
    assert_eq!(read_answer(b"oops", b"first\nAPI Error: 529\n  \n", "no answer", "no verdict").unwrap_err(), "API Error: 529");
    assert_eq!(read_answer(b"", b" \n", "no answer", "no verdict").unwrap_err(), "no answer");
}

#[test]
fn a_run_is_given_its_message_and_says_when_claude_cannot_start() {
    let mut cat = Command::new("cat");
    cat.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    assert_eq!(ask(cat, r#"{"structured_output":{"a":1}}"#, "no answer", "none").unwrap(), json!({ "a": 1 }));
    assert!(start(Command::new("/no/such/claude")).unwrap_err().starts_with("Could not start Claude Code: "));
}
