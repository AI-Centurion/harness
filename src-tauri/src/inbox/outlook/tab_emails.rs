//! Which new Outlook emails open a tab in Collaborate, kept in the settings table. Outlook has no categories as Gmail
//! does; its Focused inbox is the nearest to Gmail's Primary tab.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::sync::Folders;
use super::TAB_EMAILS_KEY;
use crate::{db, with_db, Db};

/// Which new emails open a tab in Collaborate: those in the Focused part of the inbox, all in the inbox, or none.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Default)]
#[serde(rename_all = "lowercase")]
pub enum TabEmails {
    #[default]
    Focused,
    Inbox,
    None,
}

impl TabEmails {
    /// Whether it includes the email `message`, as Graph gives it.
    pub fn includes(self, message: &Value, folders: &Folders) -> bool {
        let in_inbox = message["parentFolderId"] == folders.inbox.as_str();
        match self {
            TabEmails::None => false,
            TabEmails::Inbox => in_inbox,
            // A mailbox with the Focused inbox turned off calls every email focused.
            TabEmails::Focused => in_inbox && message["inferenceClassification"] != "other",
        }
    }
}

/// Which new emails open a tab.
pub fn tab_emails(db: &Db) -> Result<TabEmails, String> {
    Ok(with_db(db, |c| db::get_setting(c, TAB_EMAILS_KEY))?.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default())
}

pub fn set_tab_emails(db: &Db, emails: TabEmails) -> Result<(), String> {
    with_db(db, |c| db::set_setting(c, TAB_EMAILS_KEY, &serde_json::to_string(&emails).map_err(|e| e.to_string())?))
}
