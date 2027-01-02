//! A photo or file, fetched only when the user opens it and then kept in the helper's folder.

use crate::account::{Account, FILES_FOLDER};
use crate::kept_files::kept_file_path;
use crate::parse::content::FileLocation;
use crate::private_files;

/// The full path of the message's file.
pub fn download(
    account: &Account,
    conversation: &str,
    message_id: &str,
    service_data: &str,
) -> Result<String, String> {
    let FileLocation { url } =
        serde_json::from_str(service_data).map_err(|_| "This message has no file.")?;
    if !url.starts_with("https://") && !account.linkedin.addresses.is_own(&url) {
        return Err("This message's file is not on LinkedIn.".into());
    }
    let folder = account.folder.join(FILES_FOLDER);
    let kept = kept_file_path(&folder, conversation, message_id);
    if !kept.exists() {
        let bytes = account.linkedin.get_file(&url).map_err(|f| f.reason())?;
        private_files::create_folder(&folder)
            .and_then(|_| private_files::write(&kept, &bytes))
            .map_err(|e| format!("Could not keep the file: {e}"))?;
    }
    Ok(kept.to_string_lossy().into_owned())
}
