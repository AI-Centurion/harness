//! Whether a pull request that changes interface files shows the change in its description (description_screenshots.rs).

use super::*;

/// The extensions of files that draw an interface.
const UI_EXTENSIONS: [&str; 18] =
    ["tsx", "jsx", "vue", "svelte", "astro", "css", "scss", "sass", "less", "html", "htm", "hbs", "ejs", "pug", "cshtml", "razor", "xaml", "storyboard"];
/// Folders whose files never reach the user's screen.
const OFF_SCREEN_FOLDERS: [&str; 20] = [
    "test", "tests", "__tests__", "spec", "e2e", "cypress", "playwright", "stories", ".storybook", "mock", "mocks", "__mocks__", "fixtures",
    "__fixtures__", "__snapshots__", "generated", "__generated__", "dist", "node_modules", "vendor",
];
/// Parts between a file's name and its extension that mark a test, a story, a mock or a generated file.
const OFF_SCREEN_MARKS: [&str; 10] = ["test", "tests", "spec", "stories", "story", "mock", "generated", "gen", "g", "min"];

/// Whether pull request `number`, whose description is `description`, changes interface files and has neither a picture
/// nor a reason. `files` is gh's list of its files, cut short at 100, and `changed_count` how many it changes: only when
/// the part listed holds no interface file and more are left is the whole list read, once for each `head` commit.
/// A list or a description that cannot be read counts as lacking, as it may hide a missing picture.
pub(super) fn lacks_screenshots(cwd: &Path, number: u64, head: &str, description: &str, files: &Value, changed_count: u64) -> bool {
    if shows_or_explains(description) {
        return false;
    }
    let listed = files.as_array().map_or(&[][..], |f| f);
    if listed.iter().filter_map(|f| f["path"].as_str()).any(is_ui_file) {
        return true;
    }
    if changed_count <= listed.len() as u64 {
        return false;
    }
    let whole = cached(cwd, &format!("ui-files-{number}-{head}"), Duration::from_secs(24 * 3600), || {
        let all = changed_files(cwd, &number.to_string())?;
        Ok(all.iter().filter_map(|f| f["filename"].as_str()).any(is_ui_file).into())
    });
    whole.map_or(true, |found| found == true)
}

/// `lacks_screenshots` of `pr` as `gh pr view` or `gh pr list` gives it, with the fields number, headRefOid, body, files
/// and changedFiles.
pub fn pr_lacks_screenshots(cwd: &Path, pr: &Value) -> bool {
    let text = |k: &str| pr[k].as_str().unwrap_or_default();
    lacks_screenshots(cwd, pr["number"].as_u64().unwrap_or_default(), text("headRefOid"), text("body"), &pr["files"], pr["changedFiles"].as_u64().unwrap_or_default())
}

/// Whether the file at `path` draws an interface, by its extension: tests, stories, mocks and generated files do not.
pub(super) fn is_ui_file(path: &str) -> bool {
    let path = path.to_ascii_lowercase();
    let (folders, name) = path.rsplit_once('/').unwrap_or(("", &path));
    let mut parts = name.split('.').skip(1).collect::<Vec<_>>();
    let is_ui = parts.pop().is_some_and(|e| UI_EXTENSIONS.contains(&e));
    is_ui && !parts.iter().any(|p| OFF_SCREEN_MARKS.contains(p)) && !folders.split('/').any(|f| OFF_SCREEN_FOLDERS.contains(&f))
}
