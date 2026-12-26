//! Whether a pull request that changes what is on screen shows it: its description needs a picture, or a reason in a
//! fixed form (prompts/production.md tells workers both).

use super::*;

/// The line that says there is nothing to picture.
const NOTHING_CHANGED: &str = "no screenshots: nothing on screen changed";
/// The line that says taking the pictures failed; `COMMAND` and `ERROR` lines must come with it.
const ATTEMPT_FAILED: &str = "no screenshots: the attempt failed";
const COMMAND: &str = "command:";
const ERROR: &str = "error:";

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

/// Whether `description` holds a picture, or says why it has none: nothing on screen changed, or an attempt failed, with
/// its command and its error. Code blocks and comments do not count.
pub(super) fn shows_or_explains(description: &str) -> bool {
    let text = visible_text(description);
    has_picture(&text) || has_reason(&text)
}

/// `description` without its code blocks, fenced or indented, and its HTML comments.
fn visible_text(description: &str) -> String {
    let mut text = without_indented_code(&lines_outside_fences(description));
    while let Some(start) = text.find("<!--") {
        // GitHub hides everything after a comment that is not closed.
        let end = text[start..].find("-->").map_or(text.len(), |e| start + e + 3);
        text.replace_range(start..end, "");
    }
    text
}

/// `lines` without the code blocks made by indenting: four spaces or a tab after an empty line. Under a list item that is
/// the item's own text.
fn without_indented_code(lines: &[&str]) -> String {
    let (mut in_list, mut may_start) = (false, true);
    let mut kept = String::new();
    for line in lines {
        let indented = line.starts_with("    ") || line.starts_with('\t');
        let empty = line.trim().is_empty();
        if indented && !empty && !in_list && may_start {
            continue;
        }
        if !empty && !indented {
            let start = line.trim_start();
            in_list = ["- ", "* ", "+ "].iter().any(|m| start.starts_with(m)) || start.trim_start_matches(|c: char| c.is_ascii_digit()).starts_with(". ");
        }
        may_start = empty;
        kept.push_str(line);
        kept.push('\n');
    }
    kept
}

/// Whether `text` has a line with a reason for having no picture, in the form prompts/production.md gives.
fn has_reason(text: &str) -> bool {
    let lines: Vec<String> = text.lines().map(|l| l.trim().trim_start_matches(['-', '*', ' ']).replace("**", "").to_lowercase()).collect();
    let says = |start: &str| lines.iter().any(|l| l.starts_with(start));
    let gives = |label: &str| lines.iter().any(|l| l.strip_prefix(label).is_some_and(|rest| rest.chars().any(char::is_alphanumeric)));
    says(NOTHING_CHANGED) || says(ATTEMPT_FAILED) && gives(COMMAND) && gives(ERROR)
}

/// Whether `text` shows a picture that is no badge: Markdown's `![…](address)` or an `<img>` tag. Code in backticks
/// shows none.
fn has_picture(text: &str) -> bool {
    text.lines().map(without_inline_code).any(|line| markdown_images(&line).chain(img_tags(&line)).any(|address| is_picture(&address)))
}

/// `line` without what is between backticks.
fn without_inline_code(line: &str) -> String {
    line.split('`').step_by(2).collect()
}

/// The address of each `![…](address)` in `line`.
fn markdown_images(line: &str) -> impl Iterator<Item = String> + '_ {
    line.split("![").skip(1).filter_map(|rest| {
        let (_, after) = rest.split_once("](")?;
        let address = after.split([')', ' ']).next()?;
        Some(address.trim_matches(['<', '>']).to_string())
    })
}

/// The `src` of each `<img>` tag in `line`.
fn img_tags(line: &str) -> impl Iterator<Item = String> + '_ {
    let lower = line.to_ascii_lowercase();
    let starts: Vec<usize> = lower.match_indices("<img ").map(|(at, _)| at).collect();
    starts.into_iter().filter_map(move |at| {
        let tag = line[at..].split('>').next()?;
        let source = lower[at..at + tag.len()].find(" src=")? + 5;
        let value = &tag[source..];
        let quote = value.chars().next().filter(|c| matches!(c, '"' | '\''));
        let address = quote.map_or_else(|| value.split_whitespace().next(), |q| value[1..].split(q).next())?;
        Some(address.to_string())
    })
}

/// Whether `address` can be a screenshot: on the web, and not a badge, which is an SVG or comes from a badge service.
fn is_picture(address: &str) -> bool {
    let address = address.to_ascii_lowercase();
    let Some(rest) = address.strip_prefix("https://").or_else(|| address.strip_prefix("http://")) else { return false };
    let mut parts = rest.split(['?', '#']).next().unwrap_or_default().split('/');
    let host = parts.next().unwrap_or_default();
    let is_badge_host = ["shields.io", "badgen.net", "badge.fury.io"].iter().any(|b| host == *b || host.ends_with(&format!(".{b}")));
    let path: Vec<&str> = parts.filter(|p| !p.is_empty()).collect();
    let is_badge = path.last().is_none_or(|name| name.ends_with(".svg")) || path.iter().any(|p| matches!(*p, "badge" | "badges"));
    !is_badge_host && !is_badge
}
