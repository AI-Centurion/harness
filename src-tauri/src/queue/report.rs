//! Reading a worker's report: its pull requests, deklonk table and repository.

use super::*;

/// The pull request numbers a `done` report gives, as `#123`, in order: the first is the item's.
pub(super) fn report_prs(report: &str) -> Vec<i64> {
    report
        .split(|c: char| c.is_whitespace())
        .filter_map(|w| {
            w.trim_end_matches(['.', ',', ':', ')'])
                .strip_prefix('#')?
                .parse()
                .ok()
        })
        .collect()
}

/// Whether a pull request's description has the deklonk "Before and after" table (a header with Function, Branches,
/// Coverage and CRAP columns, others allowed) and every function in it, after the change, is at 100% coverage with a
/// CRAP score below 10. A row whose function is marked `(before)` is skipped; a `before → after` cell, or separate
/// before and after columns, give the after value.
pub(super) fn deklonk_ready(body: &str) -> bool {
    // (function, coverage, crap) columns of the table being read.
    let mut cols: Option<(usize, usize, usize)> = None;
    let mut rows = 0;
    for line in body.lines().map(str::trim) {
        if !line.starts_with('|') {
            cols = None;
            continue;
        }
        let row: Vec<String> = line
            .trim_matches('|')
            .split('|')
            .map(|c| c.trim().to_lowercase())
            .collect();
        let Some((function, coverage, crap)) = cols else {
            cols = find_table_columns(&row);
            continue;
        };
        if skips_row(&row, function) {
            continue;
        }
        if read_after_value(&row, coverage) != Some(100.0)
            || !read_after_value(&row, crap).is_some_and(|c| c < 10.0)
        {
            return false;
        }
        rows += 1;
    }
    rows > 0
}

/// The (function, coverage, crap) columns of a deklonk table whose header is `row`, one with a Branches column; None for
/// any other row.
pub(super) fn find_table_columns(row: &[String]) -> Option<(usize, usize, usize)> {
    find_column(row, "branches")?;
    find_column(row, "function")
        .zip(find_column(row, "coverage"))
        .zip(find_column(row, "crap"))
        .map(|((f, c), r)| (f, c, r))
}

/// The header cell of `row` that names `name`: one also marked "after", else the first not marked "before".
pub(super) fn find_column(row: &[String], name: &str) -> Option<usize> {
    let named: Vec<usize> = (0..row.len()).filter(|&i| row[i].contains(name)).collect();
    named
        .iter()
        .find(|&&i| row[i].contains("after"))
        .or_else(|| named.iter().find(|&&i| !row[i].contains("before")))
        .copied()
}

/// Whether table row `row` is the header's separator or a function marked `(before)`.
pub(super) fn skips_row(row: &[String], function: usize) -> bool {
    row.iter()
        .all(|c| c.chars().all(|ch| matches!(ch, '-' | ':' | ' ')))
        || row.get(function).is_some_and(|f| f.contains("(before)"))
}

/// The number in cell `i` of `row` after the change: the last of a `before → after` cell, without `*`, `` ` `` or `%`.
pub(super) fn read_after_value(row: &[String], i: usize) -> Option<f64> {
    let cell = row.get(i)?;
    let cell = cell.rsplit("->").next()?.rsplit('→').next()?;
    cell.trim_matches(|c: char| c.is_whitespace() || matches!(c, '*' | '`' | '%'))
        .parse()
        .ok()
}

/// The main checkout of the repository that holds the item's working tree: where its pull request is.
pub(super) fn repo_folder(item: &QueueItem) -> Option<String> {
    item.worktree
        .as_deref()
        .filter(|w| !w.is_empty())
        .and_then(|w| crate::git::main_checkout(Path::new(w)))
}

/// The `owner/repo` of the first `github.com/OWNER/REPO/pull/NUMBER` link in `report`.
pub(super) fn report_repo(report: &str, number: i64) -> Option<String> {
    report.split("github.com/").skip(1).find_map(|s| {
        let mut p = s.split('/');
        let (owner, repo, pull, n) = (p.next()?, p.next()?, p.next()?, p.next()?);
        let n: String = n.chars().take_while(char::is_ascii_digit).collect();
        (pull == "pull" && n.parse() == Ok(number)).then(|| format!("{owner}/{repo}"))
    })
}

/// Where `gh` finds the item's pull request `number`: the project context whose `origin` is the repository a link in the
/// report names, since a worker can open it in a repository other than its working tree's; else `repo_folder`.
pub(super) fn pr_folder(
    projects: &[db::Project],
    item: &QueueItem,
    report: &str,
    number: i64,
) -> Option<String> {
    let folders = projects
        .iter()
        .filter(|p| p.id == item.project_id)
        .flat_map(|p| &p.project_contexts);
    report_repo(report, number)
        .and_then(|repo| {
            folders
                .map(|f| &f.path)
                .find(|f| crate::git::origin_is(Path::new(f), &repo))
                .cloned()
        })
        .or_else(|| repo_folder(item))
}
