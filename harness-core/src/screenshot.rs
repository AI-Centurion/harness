//! `harness-command screenshot <url> <file> [--phone] [--click "<button text>"]`: a picture of a web page in a headless
//! browser, so an agent need not write a browser script, nor the repository have Playwright.

use std::path::{Path, PathBuf};

use serde_json::Value;

mod browser;
use browser::Programs;

/// The picture to take.
#[derive(Debug, PartialEq)]
struct Shot<'a> {
    url: &'a str,
    /// Where to save it: a whole path, as the browser runs in another folder.
    file: PathBuf,
    /// At a phone's size rather than a desktop's.
    phone: bool,
    /// The text of the button to press first.
    click: Option<&'a str>,
}

pub fn screenshot_cli(args: &[String]) -> Result<String, String> {
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    let shot = parse(args, &cwd)?;
    let home = std::env::var("HOME").map_err(|_| "HOME is not set.".to_string())?;
    let page = browser::take(&Programs { node: "node", npm: "npm" }, Path::new(&home), &shot)?;
    Ok(report(&shot, &page))
}

/// Reads the arguments, in any order; a file that is no whole path is one in `cwd`.
fn parse<'a>(args: &'a [String], cwd: &Path) -> Result<Shot<'a>, String> {
    let usage = || crate::usage("screenshot");
    let (mut places, mut phone, mut click) = (Vec::new(), false, None);
    let mut words = args.iter().map(String::as_str);
    while let Some(word) = words.next() {
        match word {
            "--phone" => phone = true,
            "--click" if click.is_none() => click = Some(words.next().filter(|text| !text.trim().is_empty()).ok_or_else(usage)?),
            _ if word.starts_with('-') => return Err(usage()),
            _ => places.push(word),
        }
    }
    let [url, file] = places[..] else { return Err(usage()) };
    if !crate::servers::is_web_address(url) {
        return Err(format!("{url} is not an http or https address. To picture a local file, serve its folder with `harness-command server` first."));
    }
    let extension = Path::new(file).extension().map(|e| e.to_ascii_lowercase());
    if !extension.is_some_and(|e| e == "png" || e == "jpg" || e == "jpeg") {
        return Err(format!("{file} is not a picture's name: end it in .png or .jpg."));
    }
    Ok(Shot { url, file: cwd.join(file), phone, click })
}

/// What the agent is told: the file, the page's title and status, and the errors in its console.
fn report(shot: &Shot, page: &Value) -> String {
    let mut lines = vec![format!("Saved {}", shot.file.display()), format!("Page: {}", page["title"].as_str().filter(|t| !t.is_empty()).unwrap_or("(no title)"))];
    if let Some(status) = page["status"].as_u64().filter(|s| *s >= 400) {
        lines.push(format!("The server answered with status {status}, so this may be an error page."));
    }
    let errors: Vec<&str> = page["consoleErrors"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    lines.push(if errors.is_empty() { "No console errors.".into() } else { format!("Console errors ({}):", errors.len()) });
    lines.extend(errors.iter().map(|e| format!("- {e}")));
    lines.join("\n")
}

#[cfg(test)]
mod tests;
