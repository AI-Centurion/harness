//! The files the helpers download, made ready to open: the helpers name them without an ending, which Claude needs to
//! read one as a picture, and the phone page and Claude cannot open an iPhone's HEIC photos.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;

pub struct MediaFile {
    pub path: PathBuf,
    pub mime: String,
}

/// `downloaded` with the ending of its type, and a HEIC photo as a JPEG one. Each is made beside it once.
pub fn ready_to_open(downloaded: &Path, mime: &str, file_name: &str) -> Result<MediaFile, String> {
    if is_heic(mime, file_name) {
        return Ok(MediaFile { path: jpeg_of(downloaded)?, mime: "image/jpeg".into() });
    }
    let path = match ending(mime, file_name) {
        Some(ending) => linked_as(downloaded, &ending)?,
        None => downloaded.to_path_buf(),
    };
    Ok(MediaFile { path, mime: mime.into() })
}

/// Some senders give no picture type, so the name counts too.
fn is_heic(mime: &str, file_name: &str) -> bool {
    let name = file_name.to_ascii_lowercase();
    matches!(mime, "image/heic" | "image/heif") || (!mime.starts_with("image/") && (name.ends_with(".heic") || name.ends_with(".heif")))
}

fn ending(mime: &str, file_name: &str) -> Option<String> {
    let of_picture = match mime {
        "image/jpeg" => "jpg",
        "image/png" => "png",
        "image/gif" => "gif",
        "image/webp" => "webp",
        _ => "",
    };
    if !of_picture.is_empty() {
        return Some(of_picture.into());
    }
    // The sender chose the file's name, so only a plain ending is taken from it.
    let of_name = Path::new(file_name).extension()?.to_str()?;
    (of_name.len() <= 8 && of_name.chars().all(|c| c.is_ascii_alphanumeric())).then(|| of_name.to_ascii_lowercase())
}

fn linked_as(file: &Path, ending: &str) -> Result<PathBuf, String> {
    let link = file.with_extension(ending);
    match std::fs::hard_link(file, &link) {
        Err(e) if e.kind() != ErrorKind::AlreadyExists => Err(e.to_string()),
        _ => Ok(link),
    }
}

fn jpeg_of(photo: &Path) -> Result<PathBuf, String> {
    let jpeg = photo.with_extension("jpg");
    if jpeg.exists() {
        return Ok(jpeg);
    }
    // Under a name of its own until it is whole, as the screen and Claude may ask for the same photo at once.
    let unfinished = photo.with_extension(format!("{}.jpg", uuid::Uuid::new_v4()));
    let sips = Command::new("/usr/bin/sips").args(["-s", "format", "jpeg"]).arg(photo).arg("--out").arg(&unfinished).output();
    let converted = sips.map_err(|e| e.to_string())?;
    if !converted.status.success() || !unfinished.exists() {
        return Err("This photo could not be converted to JPEG.".into());
    }
    std::fs::rename(&unfinished, &jpeg).map_err(|e| e.to_string())?;
    Ok(jpeg)
}

#[cfg(test)]
#[path = "media_file_tests.rs"]
mod tests;
