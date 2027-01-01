//! The inbox: people's messages from the services the user connects, for reading and replying in Harness. What it keeps
//! (store.rs) says nothing specific to one service; WhatsApp (whatsapp.rs) is the only service so far. Claude drafts a
//! reply (draft.rs) only when asked, and only the user's Send button sends.

pub(crate) mod draft;
pub(crate) mod store;
pub(crate) mod whatsapp;
