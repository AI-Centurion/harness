//! What a saved account signs in to: Claude or DeepSeek.

use super::*;

/// What a saved account signs in to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Claude,
    /// DeepSeek's Anthropic-compatible API. It reports no usage windows, so Automatic never sees it at a threshold.
    DeepSeek,
}

impl Kind {
    /// The Keychain service its secrets are saved under.
    pub(super) fn service(self) -> &'static str {
        match self {
            Kind::Claude => "dev.harness.desktop.claude-token",
            Kind::DeepSeek => "dev.harness.desktop.deepseek-key",
        }
    }

    /// The provider's name, for messages.
    pub(super) fn label(self) -> &'static str {
        match self {
            Kind::Claude => "Claude",
            Kind::DeepSeek => "DeepSeek",
        }
    }

    /// What its secret is called, for messages.
    pub(super) fn secret_name(self) -> &'static str {
        match self {
            Kind::Claude => "token",
            Kind::DeepSeek => "API key",
        }
    }
}
