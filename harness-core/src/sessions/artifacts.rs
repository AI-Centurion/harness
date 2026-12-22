//! The files a session published.

use super::*;

/// An artifact a session published on claude.ai.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Artifact {
    pub(super) title: String,
    pub(super) url: String,
    /// The publish result's ISO 8601 time.
    pub(super) published_at: Option<String>,
    /// The artifact's slug, or its address when the result has none: republishes share it.
    #[serde(skip)]
    pub(super) key: String,
}

/// How far one transcript has been read for artifacts, and every publish found so far.
#[derive(Default)]
pub struct ArtifactScan {
    pub(super) offset: u64,
    /// Publish calls whose result was not yet read: call id to tool name.
    pub(super) pending: HashMap<String, String>,
    pub(super) found: Vec<Artifact>,
}

/// Scans by transcript path, so a poll reads only what was written since the last one.
pub type ArtifactScans = Mutex<HashMap<PathBuf, ArtifactScan>>;

/// Claude Code's artifact tools that publish; the built-in `Artifact` tool publishes when called with no `action`.
pub(super) const PUBLISH_TOOLS: [&str; 4] = [
    "mcp__claude-artifacts__publish_files",
    "mcp__claude-artifacts__publish_version",
    "mcp__claude-artifacts__edit_version",
    "mcp__claude-artifacts__create_from_type",
];

/// The artifacts session `session_id` published, newest first, one per artifact with its latest title. Addresses come
/// only from publish results, never from text that mentions one.
pub fn session_artifacts(
    claude: &Path,
    scans: &ArtifactScans,
    session_id: &str,
) -> Result<Vec<Artifact>, String> {
    if !safe_name(session_id) {
        return Err("Not a session id.".into());
    }
    let Some(dir) = project_dir(claude, session_id) else {
        return Ok(Vec::new());
    };
    let mut paths = vec![dir.join(format!("{session_id}.jsonl"))];
    // `subagents` is Claude Code's folder for the agents a session starts with its Agent tool; a session started outside
    // Harness can still have one, and what those agents publish is the session's work.
    if let Ok(entries) = std::fs::read_dir(dir.join(session_id).join("subagents")) {
        paths.extend(
            entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|x| x == "jsonl")),
        );
    }
    let mut scans = scans.lock().map_err(|e| e.to_string())?;
    let mut all: Vec<Artifact> = Vec::new();
    for path in paths {
        let scan = scans.entry(path.clone()).or_default();
        scan_new_lines(&path, scan);
        all.extend(scan.found.iter().cloned());
    }
    all.sort_by(|a, b| b.published_at.cmp(&a.published_at));
    let mut out: Vec<Artifact> = Vec::new();
    for a in all {
        if !out.iter().any(|o| o.key == a.key) {
            out.push(a);
        }
    }
    Ok(out)
}

impl LineScan for ArtifactScan {
    fn offset(&mut self) -> &mut u64 {
        &mut self.offset
    }

    /// Adds the publishes line `text` holds.
    fn note(&mut self, text: &str) {
        let Some(record) = parse_artifact_record(text, !self.pending.is_empty()) else {
            return;
        };
        for block in record["message"]["content"]
            .as_array()
            .into_iter()
            .flatten()
        {
            if block["type"] == "tool_use" {
                note_publish_call(block, &mut self.pending);
            } else if let Some(name) = block["tool_use_id"]
                .as_str()
                .and_then(|id| self.pending.remove(id))
            {
                self.found
                    .extend(read_published_artifact(&record, block, &name));
            }
        }
    }
}

/// The transcript line `text` parsed, when it can hold a publish call or, with `has_pending`, a publish result.
pub(super) fn parse_artifact_record(text: &str, has_pending: bool) -> Option<Value> {
    // Transcripts run to tens of megabytes, so only lines that can matter are parsed.
    let call = text.contains("\"name\":\"mcp__claude-artifacts__")
        || text.contains("\"name\":\"Artifact\"");
    let result = has_pending && text.contains("claude.ai/artifact/");
    if !call && !result {
        return None;
    }
    serde_json::from_str(text).ok()
}

/// Adds the `tool_use` `block` to `pending` when it is a publish call.
pub(super) fn note_publish_call(block: &Value, pending: &mut HashMap<String, String>) {
    let (Some(id), Some(name)) = (block["id"].as_str(), block["name"].as_str()) else {
        return;
    };
    if PUBLISH_TOOLS.contains(&name) || (name == "Artifact" && block["input"]["action"].is_null()) {
        pending.insert(id.to_string(), name.to_string());
    }
}

/// The artifact that the result `block` of transcript `record`, for a call to tool `name`, published.
pub(super) fn read_published_artifact(
    record: &Value,
    block: &Value,
    name: &str,
) -> Option<Artifact> {
    if block["is_error"] == true {
        return None;
    }
    // The built-in tool's result is an object on the record; an MCP tool's is JSON in its first text block.
    let result = if name == "Artifact" {
        record["toolUseResult"].clone()
    } else {
        let text = block["content"][0]["text"]
            .as_str()
            .or(block["content"].as_str())
            .unwrap_or_default();
        serde_json::from_str(text).unwrap_or_default()
    };
    // The address is handed to open_url, so only claude.ai's own are kept.
    let url = result["url"]
        .as_str()
        .filter(|u| u.starts_with("https://claude.ai/"))?;
    Some(Artifact {
        title: result["title"].as_str().unwrap_or(url).to_string(),
        url: url.to_string(),
        published_at: record["timestamp"].as_str().map(String::from),
        key: result["slug"]
            .as_str()
            .or(result["artifact_id"].as_str())
            .unwrap_or(url)
            .to_string(),
    })
}
