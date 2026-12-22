//! Judging pull requests that have waited a minute for a verdict.

use super::*;

/// How long a pull request's head commit is open before it is judged.
pub(super) const JUDGE_AFTER: Duration = Duration::from_secs(60);
/// A diff longer than this is a no without asking the judge.
pub(super) const JUDGE_MAX_DIFF: usize = 200_000;

/// When this loop first saw each folder's pull request at each head commit.
pub(super) static FIRST_SEEN: LazyLock<Mutex<HashMap<(String, i64, String), Instant>>> =
    LazyLock::new(Mutex::default);

/// One background loop, every 30 s: judges each open pull request the user wrote, in every folder of every project,
/// once its head commit has been open a minute, and saves the verdict; it merges nothing. A push moves the head, which
/// drops the verdict, so the new head is judged again. Judges run one at a time.
pub fn judge_prs(app: AppHandle) {
    std::thread::spawn(move || loop {
        if let Err(e) = judge_step(&app) {
            eprintln!("judge: {e}");
        }
        std::thread::sleep(Duration::from_secs(30));
    });
}

pub(super) fn judge_step(app: &AppHandle) -> Result<(), String> {
    let db = app.state::<Db>();
    let projects = with_db(&db, |c| db::list_projects(c, false))?;
    let verdicts = with_db(&db, db::verdicts)?;
    // A repository in two folders is judged once.
    let mut heads = HashSet::new();
    let mut seen = HashSet::new();
    for project in &projects {
        for folder in project.project_contexts.iter().map(|f| f.path.as_str()) {
            // Not a GitHub repository, or GitHub did not answer: its verdicts stay until it does.
            let Ok(prs) = crate::git::pull_requests(Path::new(folder)) else {
                continue;
            };
            let prs = prs.as_array().map_or(&[][..], |v| v);
            let open = |n: i64, head: &str| {
                prs.iter()
                    .any(|p| p["number"] == n && p["headRefOid"] == head)
            };
            for v in verdicts
                .iter()
                .filter(|v| v.folder == folder && !open(v.number, &v.head))
            {
                with_db(&db, |c| db::delete_verdict(c, folder, v.number))?;
            }
            for pr in prs {
                let (Some(number), Some(head)) = (pr["number"].as_i64(), pr["headRefOid"].as_str())
                else {
                    continue;
                };
                let key = (folder.to_string(), number, head.to_string());
                seen.insert(key.clone());
                let first = *FIRST_SEEN
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .entry(key)
                    .or_insert_with(Instant::now);
                // Only the user's own, ready pull requests: someone else's is theirs to merge. One from an item that
                // waits for the user (overnight.rs) gets no verdict, so nothing offers to merge it without them.
                if pr["mine"] != true || pr["isDraft"] == true || !heads.insert(head.to_string()) {
                    continue;
                }
                if with_db(&db, |c| db::pr_waits_for_user(c, folder, number))? {
                    continue;
                }
                let title = pr["title"].as_str().unwrap_or_default();
                match verdicts
                    .iter()
                    .find(|v| v.folder == folder && v.number == number && v.head == head)
                {
                    Some(_) => {}
                    None if first.elapsed() >= JUDGE_AFTER => {
                        let (yes, reason) = judge(app, project, folder, number)
                            .unwrap_or_else(|e| (false, format!("The judge failed: {e}")));
                        with_db(&db, |c| {
                            db::save_verdict(c, folder, number, head, yes, &reason)
                        })?;
                        eprintln!(
                            "judge: #{number} {title} in {folder}: {}: {reason}",
                            if yes { "yes" } else { "no" }
                        );
                    }
                    None => {}
                }
            }
        }
    }
    FIRST_SEEN
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .retain(|k, _| seen.contains(k));
    Ok(())
}

/// Why the judge says no to pull request `number` (`pr`, from `gh pr view`) with diff `diff` without being asked: its
/// description has no deklonk "Before and after" table that passes (`deklonk_ready`), or its diff is too long. Otherwise
/// the message the judge is asked with.
pub(super) fn judge_message(number: i64, pr: &Value, diff: &str) -> Result<String, &'static str> {
    let body = pr["body"].as_str().unwrap_or_default();
    if !deklonk_ready(body) {
        return Err("The description has no deklonk Before and after table at 100% coverage and CRAP under 10.");
    }
    if diff.len() > JUDGE_MAX_DIFF {
        return Err("The diff is too long to merge without the user.");
    }
    Ok(format!(
        "Pull request #{number}: {}\n\n## Description\n{body}\n\n## Diff\n```diff\n{diff}\n```\n",
        pr["title"].as_str().unwrap_or_default()
    ))
}

/// Asks the judge (its persona, personas::JUDGE) about pull request `number` in `folder`: whether it could merge by itself, and why.
/// A pull request `judge_message` refuses gets no without asking.
pub(super) fn judge(
    app: &AppHandle,
    project: &db::Project,
    folder: &str,
    number: i64,
) -> Result<(bool, String), String> {
    let cwd = Path::new(folder);
    let n = number.to_string();
    let pr: Value = serde_json::from_str(&crate::git::run(
        "gh",
        cwd,
        &["pr", "view", &n, "--json", "title,body"],
    )?)
    .map_err(|e| e.to_string())?;
    let diff = crate::git::run("gh", cwd, &["pr", "diff", &n])?;
    let message = match judge_message(number, &pr, &diff) {
        Ok(m) => m,
        Err(no) => return Ok((false, no.into())),
    };
    let title = format!(
        "#{number} in {}",
        cwd.file_name().and_then(|n| n.to_str()).unwrap_or(folder)
    );
    crate::system_runs::recorded(app, personas::JUDGE, &title, |session| {
        ask(app, project, cwd, &message, session)
    })
}

/// Has the judge answer `message` about a pull request in `cwd`, as Claude Code session `session`.
fn ask(
    app: &AppHandle,
    project: &db::Project,
    cwd: &Path,
    message: &str,
    session: &str,
) -> Result<(bool, String), String> {
    let db = app.state::<Db>();
    let account = with_db(&db, |c| accounts::pick(c, project.choice()))?;
    let login = accounts::login(&db, &account)?;
    let me = with_db(&db, |c| personas::role(c, personas::JUDGE))?;
    let home_dir = home(app)?;
    let settings = with_db(&db, |c| {
        crate::plugins::settings_for(c, &home_dir, &me.name)
    })?
    .to_string();
    let model = if me.model.is_empty() {
        "fable"
    } else {
        me.model.as_str()
    };
    let schema = json!({
        "type": "object",
        "properties": { "yes": { "type": "boolean" }, "reason": { "type": "string" } },
        "required": ["yes", "reason"],
        "additionalProperties": false,
    })
    .to_string();
    let mut cmd = Command::new("claude");
    cmd.current_dir(cwd)
        .args(["-p", "--session-id", session, "--model", model])
        .args(["--output-format", "json", "--json-schema", &schema])
        .args([
            "--tools",
            &me.tool_flag(),
            "--permission-mode",
            "dontAsk",
            "--settings",
            &settings,
        ])
        .args([
            "--strict-mcp-config",
            "--disable-slash-commands",
            "--exclude-dynamic-system-prompt-sections",
        ])
        .args(["--append-system-prompt", &me.body])
        .arg("--plugin-dir")
        .arg(crate::plugin_dir(app))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    login.apply(&mut cmd);
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Could not start Claude Code: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        use std::io::Write;
        let _ = stdin.write_all(message.as_bytes());
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_slice(&out.stdout).map_err(|_| {
        let err = String::from_utf8_lossy(&out.stderr);
        err.lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("it gave no answer")
            .to_string()
    })?;
    let b = &v["structured_output"];
    match (
        v["is_error"] == true,
        b["yes"].as_bool(),
        b["reason"].as_str(),
    ) {
        (false, Some(yes), Some(reason)) => Ok((yes, reason.trim().to_string())),
        _ => Err(v["result"]
            .as_str()
            .filter(|r| !r.is_empty())
            .unwrap_or("it returned no verdict")
            .to_string()),
    }
}
