//! Each project context's map: its folders and files in `context_entries`, with short descriptions a Haiku run (the
//! mapper, its persona prompts/personas/context-mapper.md) writes when the context is first seen and updates after a pull request in it merges.
//! The triager gets the most changed part of it in its system prompt (`section`), so it need not search for where the
//! work lives.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{LazyLock, Mutex};

use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

use crate::db::{self, ContextEntry};
use crate::{accounts, personas, with_db, Db};

/// Listing lines per mapper run: about 15k tokens, well inside what Haiku reads well at once.
const CHUNK: usize = 600;
/// Lines of the map in a triage prompt, across all of a project's contexts: about 3k tokens.
const BUDGET: usize = 150;
/// Files larger than this get no line count: generated or data, not code to plan around.
const MAX_BYTES: u64 = 2_000_000;
/// The diff a merge update reads, in characters.
const MAX_DIFF: usize = 60_000;

/// Contexts being mapped or updated now, as (project id, path), so a context has one mapper at a time.
static BUSY: LazyLock<Mutex<HashSet<(String, String)>>> = LazyLock::new(Mutex::default);
/// Contexts whose first map was started this run: one that fails is tried again at the next start, not every tick.
static TRIED: LazyLock<Mutex<HashSet<(String, String)>>> = LazyLock::new(Mutex::default);

/// From the queue's tick: maps the contexts with no map yet, and updates the maps of the repositories a pull request
/// merged into since the last tick (`git::take_merges`).
pub fn step(app: &AppHandle) {
    let db = app.state::<Db>();
    let merges = crate::git::take_merges();
    for (folder, number) in merges {
        let folder = folder.to_string_lossy().into_owned();
        for project in with_db(&db, |c| db::projects_with_context(c, &folder)).unwrap_or_default() {
            start(app, project, folder.clone(), Some(number));
        }
    }
    for key in with_db(&db, db::unmapped_contexts).unwrap_or_default() {
        if TRIED
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(key.clone())
        {
            start(app, key.0, key.1, None);
        }
    }
}

/// Maps the context on its own thread, or updates its map after pull request `merged`; skipped while it has a mapper.
fn start(app: &AppHandle, project: String, context: String, merged: Option<u32>) {
    let key = (project.clone(), context.clone());
    if !BUSY
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(key.clone())
    {
        // shortcut: a merge while the context is being mapped is not mapped again; the next merge there catches it up.
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let result = match merged {
            None => map(&app, &project, &context),
            Some(n) => update(&app, &project, &context, n),
        };
        if let Err(e) = result {
            eprintln!("context map: {context}: {e}");
        }
        BUSY.lock().unwrap_or_else(|e| e.into_inner()).remove(&key);
    });
}

/// Lists the context into the database, then has the mapper describe it, a chunk of the listing at a time.
fn map(app: &AppHandle, project: &str, context: &str) -> Result<(), String> {
    let entries = list(Path::new(context))?;
    let db = app.state::<Db>();
    with_db(&db, |c| {
        db::sync_context_entries(c, project, context, &entries)
    })?;
    let lines: Vec<String> = entries.iter().map(|(p, n)| listed(p, *n, None)).collect();
    let chunks = chunks(&lines);
    let name = base_name(context);
    for (i, chunk) in chunks.iter().enumerate() {
        let message = format!(
            "Map `{name}`. Listing part {} of {}: each folder ends in `/` (`./` is `{name}` itself), each file has its line count.\n\n{}\n",
            i + 1,
            chunks.len(),
            chunk.join("\n")
        );
        let described = ask(app, project, context, &message)?;
        with_db(&db, |c| {
            db::set_context_descriptions(c, project, context, &described)
        })?;
    }
    Ok(())
}

/// After pull request `number` merged into the context: lists it again, then has the mapper rewrite what the change
/// made wrong, seeing the diff and each folder it touched with that folder's entries.
fn update(app: &AppHandle, project: &str, context: &str, number: u32) -> Result<(), String> {
    let dir = Path::new(context);
    // shortcut: the listing and line counts come from the local checkout, which `clean_up` fast-forwards only when clean.
    let entries = list(dir)?;
    let db = app.state::<Db>();
    with_db(&db, |c| {
        db::sync_context_entries(c, project, context, &entries)
    })?;
    let n = number.to_string();
    let changed = crate::git::run("gh", dir, &["pr", "diff", &n, "--name-only"])?;
    let mut diff = crate::git::run("gh", dir, &["pr", "diff", &n])?;
    if diff.len() > MAX_DIFF {
        let cut = (0..=MAX_DIFF)
            .rev()
            .find(|&i| diff.is_char_boundary(i))
            .unwrap_or(0);
        diff.truncate(cut);
        diff.push_str("\n… (the rest of the diff is cut)");
    }
    let rows = with_db(&db, |c| db::context_entries(c, project, context))?;
    let shown = touched(&rows, &relative(dir, &changed));
    if shown.is_empty() {
        return Ok(());
    }
    let message = format!(
        "Pull request #{number} merged into `{}`. Below are the folders it touched, each with its entries and their current descriptions, then its diff. Return only the entries whose description should change, with the new text, or an empty one to clear it. Return none if nothing changes.\n\n{}\n\n```diff\n{diff}\n```\n",
        base_name(context),
        shown.join("\n")
    );
    let described = ask(app, project, context, &message)?;
    with_db(&db, |c| {
        db::set_context_descriptions(c, project, context, &described)
    })
}

/// The changed paths `gh` gives from the repository's root, as paths from `dir`; ones outside it are dropped.
fn relative(dir: &Path, changed: &str) -> Vec<String> {
    let prefix = crate::git::run("git", dir, &["rev-parse", "--show-prefix"]).unwrap_or_default();
    let prefix = prefix.trim();
    changed
        .lines()
        .filter_map(|l| l.trim().strip_prefix(prefix))
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect()
}

/// For each folder holding a changed path (and each above it): the folder's line, then its entries'.
fn touched(rows: &[ContextEntry], changed: &[String]) -> Vec<String> {
    let mut folders: Vec<String> = changed
        .iter()
        .flat_map(|p| ancestors(p))
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    folders.sort();
    let mut out = Vec::new();
    for folder in folders {
        let Some(row) = rows.iter().find(|r| r.path == folder) else {
            continue;
        };
        out.push(listed(
            &row.path,
            row.lines,
            Some(row.description.as_deref().unwrap_or("(none)")),
        ));
        for child in rows
            .iter()
            .filter(|r| parent(&r.path) == folder && r.path != folder)
        {
            out.push(format!(
                "  {}",
                listed(
                    &child.path,
                    child.lines,
                    Some(child.description.as_deref().unwrap_or("(none)"))
                )
            ));
        }
    }
    out
}

/// One listing line: the path, a file's line count, and a description when given.
fn listed(path: &str, lines: Option<i64>, description: Option<&str>) -> String {
    let mut s = path.to_string();
    if let Some(n) = lines {
        s += &format!(" ({n} lines)");
    }
    if let Some(d) = description {
        s += &format!(": {d}");
    }
    s
}

/// The listing cut into runs of about `CHUNK` lines, keeping each top-level folder in one run when it fits.
fn chunks(lines: &[String]) -> Vec<Vec<String>> {
    let top = |l: &str| l.split_once('/').map(|(t, _)| t.to_string());
    let mut groups: Vec<Vec<String>> = Vec::new();
    for line in lines {
        match groups.last_mut() {
            Some(g) if top(line).is_some() && top(line) == top(&g[0]) => g.push(line.clone()),
            _ => groups.push(vec![line.clone()]),
        }
    }
    let mut out: Vec<Vec<String>> = Vec::new();
    for group in groups {
        for part in group.chunks(CHUNK) {
            match out.last_mut() {
                Some(last) if last.len() + part.len() <= CHUNK => last.extend_from_slice(part),
                _ => out.push(part.to_vec()),
            }
        }
    }
    out
}

/// The folder's files as git tracks them (all files but hidden ones, `node_modules` and `target` outside git), with
/// each folder above them, ending in `/`, and `./` for the folder itself, in path order.
fn list(dir: &Path) -> Result<Vec<(String, Option<i64>)>, String> {
    if !dir.is_dir() {
        return Err("the folder is not there".into());
    }
    let files: Vec<String> =
        if crate::git::run("git", dir, &["rev-parse", "--is-inside-work-tree"]).is_ok() {
            crate::git::run("git", dir, &["ls-files", "-z"])?
                .split('\0')
                .filter(|f| !f.is_empty())
                .map(String::from)
                .collect()
        } else {
            let mut found = Vec::new();
            walk(dir, dir, &mut found);
            found
        };
    let mut entries: HashMap<String, Option<i64>> = HashMap::from([("./".to_string(), None)]);
    for f in &files {
        entries.insert(f.clone(), line_count(&dir.join(f)));
        for a in ancestors(f) {
            entries.entry(a).or_insert(None);
        }
    }
    let mut entries: Vec<_> = entries.into_iter().collect();
    entries.sort();
    Ok(entries)
}

/// The files under `dir` as paths from `root`, for a folder outside git.
/// shortcut: skips only hidden entries, `node_modules` and `target`; a folder with other build output lists it too.
fn walk(root: &Path, dir: &Path, found: &mut Vec<String>) {
    let Ok(read) = std::fs::read_dir(dir) else {
        return;
    };
    for e in read.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with('.')
            || name == "node_modules"
            || name == "target"
            || found.len() >= 20_000
        {
            continue;
        }
        let path = e.path();
        match e.file_type() {
            Ok(t) if t.is_dir() => walk(root, &path, found),
            Ok(t) if t.is_file() => found.extend(
                path.strip_prefix(root)
                    .ok()
                    .map(|p| p.to_string_lossy().into_owned()),
            ),
            _ => {}
        }
    }
}

/// A text file's line count; none for a binary, missing or very large one.
fn line_count(path: &Path) -> Option<i64> {
    if std::fs::metadata(path).ok()?.len() > MAX_BYTES {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    if bytes[..bytes.len().min(8000)].contains(&0) {
        return None;
    }
    let n = bytes.iter().filter(|&&b| b == b'\n').count()
        + usize::from(bytes.last().is_some_and(|&b| b != b'\n'));
    Some(n as i64)
}

/// The folders above `path`, each ending in `/`, from the top, then `./`: `a/b/c.rs` gives `a/`, `a/b/` and `./`.
fn ancestors(path: &str) -> Vec<String> {
    let trimmed = path.trim_end_matches('/');
    let mut out: Vec<String> = trimmed
        .match_indices('/')
        .map(|(i, _)| format!("{}/", &trimmed[..i]))
        .collect();
    out.push("./".into());
    out
}

/// The folder holding `path`: `a/b/` for `a/b/c.rs` and for `a/b/c/`, `./` at the top.
fn parent(path: &str) -> String {
    match path.trim_end_matches('/').rfind('/') {
        Some(i) => path[..=i].to_string(),
        None => "./".into(),
    }
}

fn base_name(path: &str) -> &str {
    Path::new(path)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(path)
}

/// Runs the mapper in `context` on `message`, returning the (path, description) pairs it wrote.
fn ask(
    app: &AppHandle,
    project: &str,
    context: &str,
    message: &str,
) -> Result<Vec<(String, String)>, String> {
    let title = format!("Map {}", base_name(context));
    crate::system_runs::recorded(app, personas::MAPPER, &title, |session| {
        ask_mapper(app, project, context, message, session)
    })
}

/// Has the mapper answer `message` about `context`, as Claude Code session `session`.
fn ask_mapper(
    app: &AppHandle,
    project: &str,
    context: &str,
    message: &str,
    session: &str,
) -> Result<Vec<(String, String)>, String> {
    let db = app.state::<Db>();
    let account = with_db(&db, |c| {
        let choice = db::list_projects(c, true)?
            .into_iter()
            .find(|p| p.id == project)
            .and_then(|p| p.choice().map(String::from));
        accounts::pick(c, choice.as_deref())
    })?;
    let login = accounts::login(&db, &account)?;
    let me = with_db(&db, |c| personas::role(c, personas::MAPPER))?;
    let home = app.path().home_dir().map_err(|e| e.to_string())?;
    let settings = with_db(&db, |c| crate::plugins::settings_for(c, &home, &me.name))?.to_string();
    let model = if me.model.is_empty() {
        "haiku"
    } else {
        me.model.as_str()
    };
    let schema = json!({
        "type": "object",
        "properties": { "entries": { "type": "array", "items": {
            "type": "object",
            "properties": { "path": { "type": "string" }, "description": { "type": "string" } },
            "required": ["path", "description"],
            "additionalProperties": false,
        } } },
        "required": ["entries"],
        "additionalProperties": false,
    })
    .to_string();
    let mut cmd = Command::new("claude");
    cmd.current_dir(context)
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
            .unwrap_or("the mapper gave no answer")
            .to_string()
    })?;
    let entries = v["structured_output"]["entries"]
        .as_array()
        .filter(|_| v["is_error"] != true);
    let Some(entries) = entries else {
        return Err(v["result"]
            .as_str()
            .filter(|r| !r.is_empty())
            .unwrap_or("the mapper returned no map")
            .to_string());
    };
    Ok(entries
        .iter()
        .filter_map(|e| {
            Some((
                e["path"].as_str()?.to_string(),
                e["description"].as_str()?.to_string(),
            ))
        })
        .collect())
}

/// The triager's map of the project's contexts: each context's description, its top-level folders and files, then
/// the entries changed most in the last 90 days, until `BUDGET` lines. Empty when nothing is described yet.
pub fn section(app: &AppHandle, project: &db::Project) -> Result<String, String> {
    let db = app.state::<Db>();
    let mut contexts = Vec::new();
    for f in &project.project_contexts {
        let rows = with_db(&db, |c| db::context_entries(c, &project.id, &f.path))?;
        let rows: Vec<ContextEntry> = rows
            .into_iter()
            .filter(|r| r.description.is_some())
            .collect();
        contexts.push((f.path.as_str(), rows, changes(Path::new(&f.path))));
    }
    let picked = pick(
        &contexts
            .iter()
            .map(|(_, rows, counts)| (rows.as_slice(), counts))
            .collect::<Vec<_>>(),
        BUDGET,
    );
    if picked.iter().all(|p| p.is_empty()) {
        return Ok(String::new());
    }
    let mut out = String::from("Project contexts (folder, then its main folders and files and what they hold; you start in the first):\n");
    for ((path, rows, _), picked) in contexts.iter().zip(picked) {
        let own = rows
            .iter()
            .find(|r| r.path == "./")
            .and_then(|r| r.description.as_deref());
        out += &format!(
            "- {}{}\n",
            base_name(path),
            own.map(|d| format!(": {d}")).unwrap_or_default()
        );
        for r in rows
            .iter()
            .filter(|r| r.path != "./" && picked.contains(&r.path.as_str()))
        {
            out += &format!(
                "  {}: {}\n",
                r.path,
                r.description
                    .as_deref()
                    .unwrap_or_default()
                    .replace('\n', " ")
            );
        }
    }
    Ok(out)
}

/// How many commits in the last 90 days touched each file under `dir`, by path from `dir`; empty outside git.
fn changes(dir: &Path) -> HashMap<String, usize> {
    let mut counts = HashMap::new();
    let log = crate::git::run(
        "git",
        dir,
        &[
            "log",
            "--since=90.days.ago",
            "--name-only",
            "--relative",
            "--format=",
        ],
    )
    .unwrap_or_default();
    for f in log.lines().filter(|l| !l.is_empty()) {
        *counts.entry(f.to_string()).or_insert(0) += 1;
    }
    counts
}

/// The described entries of each context to show, within `budget` lines: first every top-level one, then the rest by
/// how often they changed (a folder counts its files' changes), shallowest first among equals.
fn pick<'a>(
    contexts: &[(&'a [ContextEntry], &HashMap<String, usize>)],
    budget: usize,
) -> Vec<Vec<&'a str>> {
    let mut picked: Vec<Vec<&str>> = vec![Vec::new(); contexts.len()];
    let mut rest = Vec::new();
    let mut used = contexts.len();
    for (i, (rows, counts)) in contexts.iter().enumerate() {
        for r in rows.iter().filter(|r| r.path != "./") {
            let depth = r.path.trim_end_matches('/').matches('/').count();
            if depth == 0 {
                picked[i].push(r.path.as_str());
                used += 1;
            } else {
                let changed: usize = if r.path.ends_with('/') {
                    counts
                        .iter()
                        .filter(|(f, _)| f.starts_with(&r.path))
                        .map(|(_, n)| n)
                        .sum()
                } else {
                    counts.get(&r.path).copied().unwrap_or(0)
                };
                rest.push((changed, depth, i, r.path.as_str()));
            }
        }
    }
    rest.retain(|r| r.0 > 0);
    rest.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)).then(a.3.cmp(b.3)));
    for (_, _, i, path) in rest.into_iter().take(budget.saturating_sub(used)) {
        picked[i].push(path);
    }
    picked
}
