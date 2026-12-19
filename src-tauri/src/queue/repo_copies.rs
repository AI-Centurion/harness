//! The copies of one GitHub repository across projects: each project clones it into its own folder, so the item that
//! owns a pull request may sit in another project than the folder whose pull request list saw it.

use super::*;

/// One copy of a repository: the project it belongs to, its folder there, and that project's queue items.
pub(super) struct Copy {
    pub project: String,
    pub folder: String,
    pub items: Vec<QueueItem>,
}

/// Every project context of `projects` whose `origin` remote is the same GitHub repository as `folder`'s, as
/// (project id, folder) pairs, `folder`'s own first. Only `folder` when it has no `origin`. Each other folder's remote is
/// read once, and none is read when `folder` has no `origin`.
pub(super) fn copies_of(projects: &[db::Project], folder: &str) -> Vec<(String, String)> {
    let contexts = projects.iter().flat_map(|p| {
        p.project_contexts
            .iter()
            .map(move |f| (p.id.clone(), f.path.clone()))
    });
    let (own, others): (Vec<_>, Vec<_>) = contexts.partition(|(_, f)| f == folder);
    let Some(repo) = repo_of(folder) else {
        return own;
    };
    let mut read = HashMap::new();
    let same = others.into_iter().filter(|(_, f)| {
        read.entry(f.clone()).or_insert_with(|| repo_of(f)).as_ref() == Some(&repo)
    });
    own.into_iter().chain(same).collect()
}

/// `copies` (`copies_of`) with each project's queue items; `own`, project `project`'s, are reused rather than read again.
pub(super) fn with_items(
    c: &rusqlite::Connection,
    copies: &[(String, String)],
    project: &str,
    own: &[QueueItem],
) -> Result<Vec<Copy>, String> {
    let items = |p: &str| {
        if p == project {
            Ok(own.to_vec())
        } else {
            db::queue_items(c, p)
        }
    };
    copies
        .iter()
        .map(|(p, f)| {
            Ok(Copy {
                project: p.clone(),
                folder: f.clone(),
                items: items(p)?,
            })
        })
        .collect()
}

/// `owner/name` of the `origin` remote of `folder`, lower case.
fn repo_of(folder: &str) -> Option<String> {
    harness_core::git::origin_owner_name(Path::new(folder)).map(|r| r.to_lowercase())
}

/// The item in any of `copies` that keeps `add_finishing` from adding a `kind` item for pull request `number` on branch
/// `branch` (`taken_by`, each copy checked with its own folder), with its project; the first copy's owner wins.
pub(super) fn owner_in_copies<'a>(
    copies: &'a [Copy],
    kind: &str,
    number: i64,
    branch: &str,
) -> Option<(&'a str, &'a QueueItem)> {
    copies.iter().find_map(|c| {
        taken_by(&c.items, kind, &c.folder, number, branch).map(|i| (c.project.as_str(), i))
    })
}
