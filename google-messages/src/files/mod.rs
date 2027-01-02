//! Photos and files: receiving, downloading, uploading (PROTOCOL.md section 12).

pub mod download;
pub mod file_reference;
pub mod formats;
pub mod safe_names;
pub mod upload;

pub use file_reference::FileReference;
