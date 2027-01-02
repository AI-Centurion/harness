//! What the tests share: a client that never connects, and an output that keeps what it is given.

use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use whatsapp_rust::bot::Bot;
use whatsapp_rust::store::SqliteStore;
use whatsapp_rust::Client;

use crate::helper::Helper;
use crate::names::Names;
use crate::protocol::Output;

/// A new empty folder for test `name`.
pub fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("harness-whatsapp-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("media")).unwrap();
    folder
}

/// A client on a new session in `folder`, not connected.
pub async fn offline_client(folder: &std::path::Path) -> Arc<Client> {
    let store = SqliteStore::open(&folder.join("session.db").display().to_string()).await.unwrap();
    Bot::builder().with_backend(store).build().await.unwrap().client()
}

/// Keeps what is written to it.
#[derive(Clone, Default)]
pub struct Written(Arc<Mutex<Vec<u8>>>);

impl Write for Written {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Written {
    /// Each line written, as JSON.
    pub fn events(&self) -> Vec<serde_json::Value> {
        String::from_utf8(self.0.lock().unwrap().clone()).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect()
    }
}

/// A helper on a new folder for test `name`, and what it writes.
pub fn helper(name: &str) -> (Helper, Written) {
    let folder = folder(name);
    let written = Written::default();
    let helper = Helper { output: Output::new(written.clone()), names: Names::open(folder.join("names.json")), folder };
    (helper, written)
}
