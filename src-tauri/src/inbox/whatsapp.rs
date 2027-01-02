//! WhatsApp, as a linked device of the user's own account, through the helper in `whatsapp/` (Rust, on the
//! whatsapp-rust library).

use super::helper::Service;
use super::helper_build::HelperSource;

/// Its helper shows a code to scan as soon as it starts with no account linked. When the account was linked with the
/// older Go helper, it says so as `unlinked` instead, so that the setting that starts it with Harness is cleared.
pub const WHATSAPP: Service =
    Service { id: "whatsapp", name: "WhatsApp", source: HelperSource::CargoPackage("harness-whatsapp"), arguments: &[], link_argument: None, environment: None };
