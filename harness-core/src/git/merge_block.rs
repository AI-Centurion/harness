//! Why GitHub reports a pull request's merge as blocked (`mergeStateStatus` BLOCKED).

use super::*;

/// The reason a BLOCKED pull request cannot merge: an unmet branch rule, a `gh` login without the `workflow` scope
/// (GitHub's answer depends on the login that asks, and one without it may read BLOCKED for a pull request that
/// changes workflow files), or a reason that could not be worked out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MergeBlock {
    Rule,
    WorkflowScope,
    Unknown,
}

/// The base branch's required checks by name, and whether every rule on it could be evaluated (see `required_checks_from`).
#[derive(Debug, Default, PartialEq, Eq)]
pub struct RequiredChecks {
    pub names: Vec<String>,
    pub complete: bool,
}

/// The reason, from whether a branch rule is unmet (`unmet_rules`; None when it cannot be told), whether the pull request
/// changes files under `.github/workflows/`, and the login's scopes (None when unknown). An unmet rule wins; the
/// missing scope is named only when the rules were all read and are all met.
pub fn merge_block(unmet_rules: Option<bool>, changes_workflows: bool, scopes: Option<&[String]>) -> MergeBlock {
    match (unmet_rules, scopes) {
        (Some(true), _) => MergeBlock::Rule,
        (Some(false), Some(scopes)) if changes_workflows && !scopes.iter().any(|s| s == "workflow") => MergeBlock::WorkflowScope,
        _ => MergeBlock::Unknown,
    }
}

/// Whether any of `paths` is a GitHub Actions workflow file.
pub fn changes_workflows<'a>(mut paths: impl Iterator<Item = &'a str>) -> bool {
    paths.any(|p| p.starts_with(".github/workflows/"))
}

/// Whether a branch rule keeps the pull request from merging: a review GitHub still asks for (`review_decision`
/// REVIEW_REQUIRED or CHANGES_REQUESTED), or a required check of `required` that has failed, is still running or has
/// not reported in `rollup`. None when no rule is unmet but the rules could not all be read or evaluated.
pub fn unmet_rules(review_decision: &str, required: Option<&RequiredChecks>, rollup: &[Value]) -> Option<bool> {
    if matches!(review_decision, "REVIEW_REQUIRED" | "CHANGES_REQUESTED") {
        return Some(true);
    }
    let required = required?;
    let passed = |name: &str| rollup.iter().any(|c| check_name(c) == name && run_state(c) == "passed");
    if required.names.iter().any(|n| !passed(n)) {
        return Some(true);
    }
    required.complete.then_some(false)
}

/// The required checks of the rules GitHub applies to a branch (`rules`, from `rules/branches/{branch}`) and of its
/// classic protection (`protection`, the `protection` of `branches/{branch}`, which shows only required checks to a
/// non-admin). `complete` is false when a rule could block a merge in a way this does not evaluate; review rules are
/// evaluated through the pull request's review decision.
/// shortcut: classic protection's other settings (conversation resolution, signed commits) are hidden from a
/// non-admin, so they are taken as not set; read `branches/{branch}/protection` when the login is an admin if that misleads.
pub fn required_checks_from(rules: &[Value], protection: &Value) -> RequiredChecks {
    let mut found = RequiredChecks { names: Vec::new(), complete: true };
    let contexts = |list: &Value| list.as_array().into_iter().flatten().filter_map(|c| c["context"].as_str().or(c.as_str()).map(String::from)).collect::<Vec<_>>();
    for rule in rules {
        match rule["type"].as_str() {
            Some("required_status_checks") => found.names.extend(contexts(&rule["parameters"]["required_status_checks"])),
            Some("pull_request") if rule["parameters"]["required_review_thread_resolution"] != true => {}
            Some("deletion" | "non_fast_forward" | "creation") => {}
            _ => found.complete = false,
        }
    }
    let classic = &protection["required_status_checks"];
    if classic["enforcement_level"].as_str().is_some_and(|level| level != "off") {
        found.names.extend(contexts(&classic["contexts"]));
    }
    found
}

/// The scopes in the `X-Oauth-Scopes` header of `gh api -i` output `response`. None when the header is missing or
/// blank: fine-grained and GitHub App tokens send none.
pub fn scopes_from_headers(response: &str) -> Option<Vec<String>> {
    let headers = response.lines().take_while(|l| !l.trim().is_empty());
    let value = headers.filter_map(|l| l.split_once(':')).find(|(name, _)| name.trim().eq_ignore_ascii_case("x-oauth-scopes"))?.1;
    let scopes: Vec<String> = value.split(',').map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect();
    (!scopes.is_empty()).then_some(scopes)
}

/// Why the BLOCKED pull request into `base` with review decision `review_decision`, checks `rollup` and changed `paths`
/// cannot merge. The lookups are repository-wide and cached, as the pull request list is polled.
fn blocked_reason<'a>(cwd: &Path, base: &str, review_decision: &str, rollup: &[Value], paths: impl Iterator<Item = &'a str>) -> MergeBlock {
    let required = required_checks(cwd, base).ok();
    let unmet = unmet_rules(review_decision, required.as_ref(), rollup);
    let workflows = changes_workflows(paths);
    let scopes = if workflows && unmet == Some(false) { login_scopes(cwd) } else { None };
    merge_block(unmet, workflows, scopes.as_deref())
}

/// The `gh` login's scopes (`scopes_from_headers`), asked at most once a minute so the message goes soon after
/// `gh auth refresh` adds one. None when unknown or the call fails.
fn login_scopes(cwd: &Path) -> Option<Vec<String>> {
    let scopes = cached(cwd, "login-scopes", Duration::from_secs(60), || {
        Ok(run("gh", cwd, &["api", "-i", "user"]).ok().and_then(|out| scopes_from_headers(&out)).map_or(Value::Null, Value::from))
    });
    serde_json::from_value(scopes.ok()?).ok()
}

/// A pull request's `mergeBlock` (`pr` as `gh pr view` gives it, with `mergeStateStatus` and `baseRefName`): the
/// `blocked_reason` of a BLOCKED one, null for any other, so only those cost the lookups.
pub(super) fn merge_block_value<'a>(cwd: &Path, pr: &Value, review_decision: &str, rollup: &[Value], paths: impl Iterator<Item = &'a str>) -> Value {
    if pr["mergeStateStatus"] != "BLOCKED" {
        return Value::Null;
    }
    let reason = blocked_reason(cwd, pr["baseRefName"].as_str().unwrap_or_default(), review_decision, rollup, paths);
    serde_json::to_value(reason).unwrap_or_default()
}

/// `required_checks_from` for branch `base`, asked at most every five minutes per branch.
fn required_checks(cwd: &Path, base: &str) -> Result<RequiredChecks, String> {
    let found = cached(cwd, &format!("required-checks {base}"), Duration::from_secs(300), || {
        let rules = run("gh", cwd, &["api", "--paginate", &format!("repos/{{owner}}/{{repo}}/rules/branches/{base}"), "--jq", ".[]"])?;
        let rules: Vec<Value> = rules.lines().map(|l| serde_json::from_str(l).map_err(|e| e.to_string())).collect::<Result<_, _>>()?;
        let protection = run("gh", cwd, &["api", &format!("repos/{{owner}}/{{repo}}/branches/{base}"), "--jq", ".protection"])?;
        let protection: Value = serde_json::from_str(protection.trim()).map_err(|e| e.to_string())?;
        let found = required_checks_from(&rules, &protection);
        Ok(serde_json::json!({ "names": found.names, "complete": found.complete }))
    })?;
    let names = serde_json::from_value(found["names"].clone()).map_err(|e| e.to_string())?;
    Ok(RequiredChecks { names, complete: found["complete"] == true })
}
