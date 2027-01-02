//! Finding the user's Google Drive files and folders, and reading them as plain text.

use serde::Serialize;
use serde_json::Value;

use super::api::Google;

const FILES: &str = "https://www.googleapis.com/drive/v3/files";
const SHEETS: &str = "https://sheets.googleapis.com/v4/spreadsheets";
const FIELDS: &str = "id,name,mimeType,webViewLink,modifiedTime,viewedByMeTime,owners(displayName,me)";
/// How many files a list shows, as in the lists of repositories and folders.
const LISTED: &str = "12";

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Doc,
    Sheet,
    Slides,
    Folder,
    File,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct DriveItem {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub link: String,
    /// The owner's name, "you" for the user's own; None in a shared drive.
    pub owner: Option<String>,
    /// When the user last opened it, as Google writes times.
    pub opened_at: Option<String>,
    #[serde(skip)]
    pub modified_at: String,
}

fn item(v: &Value) -> Option<DriveItem> {
    let text = |key: &str| v[key].as_str().map(String::from);
    let kind = match v["mimeType"].as_str()? {
        "application/vnd.google-apps.document" => Kind::Doc,
        "application/vnd.google-apps.spreadsheet" => Kind::Sheet,
        "application/vnd.google-apps.presentation" => Kind::Slides,
        "application/vnd.google-apps.folder" => Kind::Folder,
        // Forms, maps, shortcuts and the like have no content to read.
        other if other.starts_with("application/vnd.google-apps.") => return None,
        _ => Kind::File,
    };
    let owner = &v["owners"][0];
    Some(DriveItem {
        id: text("id")?,
        name: text("name")?,
        kind,
        link: text("webViewLink").unwrap_or_default(),
        owner: if owner["me"] == true { Some("you".into()) } else { owner["displayName"].as_str().map(String::from) },
        opened_at: text("viewedByMeTime"),
        modified_at: text("modifiedTime").unwrap_or_default(),
    })
}

fn list(google: &Google, filter: &str, order: &str) -> Result<Vec<DriveItem>, String> {
    let fields = format!("files({FIELDS})");
    let query = [("q", filter), ("orderBy", order), ("pageSize", LISTED), ("fields", &fields), ("supportsAllDrives", "true"), ("includeItemsFromAllDrives", "true")];
    Ok(google.get(FILES, &query)?["files"].as_array().into_iter().flatten().filter_map(item).collect())
}

pub fn recent(google: &Google) -> Result<Vec<DriveItem>, String> {
    list(google, "trashed = false", "viewedByMeTime desc")
}

pub fn find(google: &Google, query: &str) -> Result<Vec<DriveItem>, String> {
    if let Some(id) = id_in_link(query) {
        return Ok(vec![get(google, &id)?]);
    }
    let name = query.trim().replace('\\', "\\\\").replace('\'', "\\'");
    list(google, &format!("name contains '{name}' and trashed = false"), "viewedByMeTime desc")
}

pub fn get(google: &Google, id: &str) -> Result<DriveItem, String> {
    let found = google.get(&format!("{FILES}/{}", crate::oauth::encode(id)), &[("fields", FIELDS), ("supportsAllDrives", "true")])?;
    item(&found).ok_or_else(|| "Harness cannot read this kind of Google Drive file.".into())
}

/// The file's id in a link to Google Docs or Drive: after `/d/` or `/folders/`, or as `?id=`.
pub fn id_in_link(text: &str) -> Option<String> {
    let rest = text.trim().strip_prefix("https://")?;
    let (host, path) = rest.split_once('/')?;
    if !matches!(host, "docs.google.com" | "drive.google.com") {
        return None;
    }
    let after = ["d/", "folders/", "?id=", "&id="].into_iter().find_map(|mark| path.split_once(mark).map(|(_, after)| after))?;
    let id: String = after.chars().take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')).collect();
    (!id.is_empty()).then_some(id)
}

/// Every file and folder directly in `folder`.
pub fn children(google: &Google, folder: &str) -> Result<Vec<DriveItem>, String> {
    let (filter, fields) = (format!("'{folder}' in parents and trashed = false"), format!("nextPageToken,files({FIELDS})"));
    let (mut found, mut page) = (Vec::new(), String::new());
    loop {
        let query = [("q", filter.as_str()), ("orderBy", "name"), ("pageSize", "1000"), ("fields", &fields), ("supportsAllDrives", "true"), ("includeItemsFromAllDrives", "true"), ("pageToken", &page)];
        let answer = google.get(FILES, &query)?;
        found.extend(answer["files"].as_array().into_iter().flatten().filter_map(item));
        match answer["nextPageToken"].as_str() {
            Some(next) => page = next.into(),
            None => return Ok(found),
        }
    }
}

/// The file's content as files to write: a document as Markdown, a spreadsheet as one CSV file per sheet, slides as
/// their text, and any other file as it is.
pub fn read(google: &Google, item: &DriveItem) -> Result<Vec<(String, Vec<u8>)>, String> {
    let url = format!("{FILES}/{}", item.id);
    let export = |kind: &str| google.download(&format!("{url}/export"), &[("mimeType", kind)]);
    Ok(match item.kind {
        Kind::Folder => Vec::new(),
        Kind::Doc => vec![(format!("{}.md", item.name), export("text/markdown")?)],
        Kind::Slides => vec![(format!("{}.txt", item.name), export("text/plain")?)],
        Kind::Sheet => sheets(google, item)?,
        Kind::File => vec![(item.name.clone(), google.download(&url, &[("alt", "media"), ("supportsAllDrives", "true")])?)],
    })
}

fn sheets(google: &Google, item: &DriveItem) -> Result<Vec<(String, Vec<u8>)>, String> {
    let url = format!("{SHEETS}/{}", item.id);
    let about = google.get(&url, &[("fields", "sheets.properties(title,sheetType)")])?;
    let titles = about["sheets"].as_array().into_iter().flatten().map(|s| &s["properties"]).filter(|p| p["sheetType"] != "OBJECT").filter_map(|p| p["title"].as_str());
    titles
        .map(|title| {
            let range = crate::oauth::encode(&format!("'{}'", title.replace('\'', "''")));
            let values = google.get(&format!("{url}/values/{range}"), &[])?;
            Ok((format!("{} - {title}.csv", item.name), csv(&values["values"]).into_bytes()))
        })
        .collect()
}

pub fn csv(rows: &Value) -> String {
    let cell = |v: &Value| {
        let text = v.as_str().map_or_else(|| v.to_string(), String::from);
        if text.contains([',', '"', '\n', '\r']) { format!("\"{}\"", text.replace('"', "\"\"")) } else { text }
    };
    let row = |r: &Value| r.as_array().into_iter().flatten().map(cell).collect::<Vec<_>>().join(",") + "\n";
    rows.as_array().into_iter().flatten().map(row).collect()
}
