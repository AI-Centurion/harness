//! Starting an issue-report conversation, where the user reports a bug or asks for a feature, with a fresh copy of
//! Harness's source for it to read.

use super::*;

/// Where the copy of Harness's source the issue reporter reads is kept, under the app's data folder.
pub(crate) fn harness_source(data: &Path) -> PathBuf {
    data.join("harness-source")
}

/// Starts a conversation in the System project as the issue reporter, named and marked as an issue report, after
/// bringing its copy of Harness's source up to date.
pub fn start_issue_report(app: &AppHandle) -> Result<QueueItem, String> {
    let db = app.state::<Db>();
    let system = with_db(&db, db::system_project)?;
    let url = format!("https://github.com/{}.git", crate::tools::HARNESS_REPO);
    let source = crate::git::shallow_copy(&url, &harness_source(&data_dir(app)?));
    let opener = issue_report_opener(
        &app.package_info().version.to_string(),
        source.as_deref().map_err(String::as_str),
    );
    let item = begin(app, &system.id, &opener, &[], 0, personas::ISSUE_REPORTER)?;
    with_db(&db, |c| {
        db::set_item_role(c, item.id, db::ROLE_ISSUE_REPORT)
    })?;
    with_db(&db, |c| db::rename_queue_item(c, item.id, "Feature or bug"))?;
    with_db(&db, |c| db::queue_item(c, item.id))
}

/// What an issue-report conversation is told first: the Harness version running, for a bug report, and where
/// Harness's source is, or why it is missing. The issue reporter's persona does the interviewing.
pub(super) fn issue_report_opener(version: &str, source: Result<&Path, &str>) -> String {
    let start =
        format!("I want to report a bug or ask for a feature in Harness. I run Harness {version}.");
    match source {
        Ok(path) => format!("{start} Harness's source is at {}.", path.display()),
        Err(e) => format!("{start} Harness's source isn't available: {e}"),
    }
}
