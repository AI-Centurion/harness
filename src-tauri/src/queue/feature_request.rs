//! Starting a feature-request conversation, with a fresh copy of Harness's source for it to read.

use super::*;

/// Where the copy of Harness's source the feature requester reads is kept, under the app's data folder.
pub(crate) fn harness_source(data: &Path) -> PathBuf {
    data.join("harness-source")
}

/// Starts a conversation in the System project as the feature requester, named and marked as a feature request,
/// after bringing its copy of Harness's source up to date.
pub fn start_feature_request(app: &AppHandle) -> Result<QueueItem, String> {
    let db = app.state::<Db>();
    let system = with_db(&db, db::system_project)?;
    let url = format!("https://github.com/{}.git", crate::tools::FEATURE_REPO);
    let source = crate::git::shallow_copy(&url, &harness_source(&data_dir(app)?));
    let item = begin(app, &system.id, &feature_request_opener(source.as_deref().map_err(String::as_str)), &[], 0, personas::FEATURE_REQUESTER)?;
    with_db(&db, |c| db::set_item_role(c, item.id, db::ROLE_FEATURE_REQUEST))?;
    with_db(&db, |c| db::rename_queue_item(c, item.id, "Feature request"))?;
    with_db(&db, |c| db::queue_item(c, item.id))
}

/// What a feature-request conversation is told first: where Harness's source is, or why it is missing. The feature
/// requester's persona does the interviewing.
pub(super) fn feature_request_opener(source: Result<&Path, &str>) -> String {
    match source {
        Ok(path) => format!("I want to ask for a feature in Harness. Harness's source is at {}.", path.display()),
        Err(e) => format!("I want to ask for a feature in Harness. Harness's source isn't available: {e}"),
    }
}
