//! WhatsApp, as a linked device of the user's own account, through the helper in `whatsapp/` (on the whatsmeow library).

use super::helper::Service;

/// Its helper shows a code to scan as soon as it starts with no account linked.
pub const WHATSAPP: Service = Service { id: "whatsapp", name: "WhatsApp", source: "whatsapp", arguments: &[], link_argument: None };
