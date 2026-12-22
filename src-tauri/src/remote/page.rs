//! The built UI's files, which the loader on the relay fetches through the tunnel.

use super::*;

pub(super) const NO_PAGE: &str =
    "No such page. In a development build, run `npm run build` so there is a page to serve.";

/// A file of the built UI, embedded in the app at build time, as the window loads it: its bytes and type.
pub(super) fn page_file(app: &AppHandle, path: &str) -> Option<(Vec<u8>, String)> {
    if let Some(asset) = app.asset_resolver().get(path.to_string()) {
        return Some((asset.bytes, asset.mime_type));
    }
    #[cfg(debug_assertions)]
    if let Some(file) = dev_file(path) {
        return Some(file);
    }
    None
}

/// A development build embeds no UI (the window loads it from the Vite dev server), so it serves what
/// `npm run build` last wrote to the repository's dist/ folder. Never compiled into a release build.
#[cfg(debug_assertions)]
pub(super) fn dev_file(path: &str) -> Option<(Vec<u8>, String)> {
    let root = std::fs::canonicalize(concat!(env!("CARGO_MANIFEST_DIR"), "/../dist")).ok()?;
    let relative = match path.trim_start_matches('/') {
        "" => "index.html",
        p => p,
    };
    // The path comes from the network: canonicalize resolves `..` and symlinks, so anything outside dist/ fails here.
    let file = std::fs::canonicalize(root.join(relative))
        .ok()
        .filter(|f| f.starts_with(&root) && f.is_file())?;
    let bytes = std::fs::read(&file).ok()?;
    let mime = tauri::utils::mime_type::MimeType::parse(&bytes, &file.to_string_lossy());
    Some((bytes, mime))
}
