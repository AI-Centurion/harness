//! The folders a project's triager and workers run in.

use super::*;

/// The project's main folder: its first folder, else its own folder under the home folder.
pub(super) fn main_folder(app: &AppHandle, project: &db::Project) -> Result<String, String> {
    match project.project_contexts.first() {
        Some(f) => Ok(f.path.clone()),
        None => Ok(workspace::ensure(&home(app)?, &project.id)?
            .to_string_lossy()
            .into_owned()),
    }
}

/// Where the project's triagers start: the main folder's triage copy (`git::triage_copy`), brought up to GitHub's
/// default branch first when `update`, so they read the code as merged, whatever branch or edits the main checkout
/// has; the main folder when there is no copy. A failed update leaves the copy as it was.
pub(super) fn triage_folder(
    app: &AppHandle,
    project: &db::Project,
    update: bool,
) -> Result<String, String> {
    let (home, main) = (home(app)?, main_folder(app, project)?);
    if update {
        if let Err(e) = crate::git::update_triage_copy(&home, Path::new(&main)) {
            eprintln!("triage copy of {main}: {e}");
        }
    }
    let copy = crate::git::triage_copy(&home, Path::new(&main));
    Ok(if copy.join(".git").exists() {
        copy.to_string_lossy().into_owned()
    } else {
        main
    })
}
