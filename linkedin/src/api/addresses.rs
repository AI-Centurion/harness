//! The addresses the helper calls, as LinkedIn's messaging page calls them. Not checked against LinkedIn yet: the
//! GraphQL query IDs change when LinkedIn updates its page, and are kept here together so they can be replaced.

/// LinkedIn's web site; tests give a stand-in server's address.
pub const LINKEDIN: &str = "https://www.linkedin.com";

const GRAPHQL: &str = "/voyager/api/voyagerMessagingGraphQL/graphql";
const CONVERSATIONS_QUERY: &str = "messengerConversations.0d5e6781bbee71c3e51c8843c6519f48";
const MESSAGES_QUERY: &str = "messengerMessages.5846eeb71c981f11e0134cb6626cc314";
const OLDER_MESSAGES_QUERY: &str = "messengerMessages.d8ea76885a52fd5dc5317a7a3fba4f2a";
/// Messages asked for at a time.
pub const PAGE_SIZE: usize = 20;

#[derive(Clone)]
pub struct Addresses {
    pub base: String,
}

impl Addresses {
    /// The signed-in member's own profile.
    pub fn me(&self) -> String {
        format!("{}/voyager/api/me", self.base)
    }

    /// The newest conversations in the member's inbox.
    pub fn conversations(&self, profile: &str) -> String {
        self.graphql(
            CONVERSATIONS_QUERY,
            &format!("(mailboxUrn:{})", encode(profile)),
        )
    }

    /// The newest messages of a conversation.
    pub fn messages(&self, conversation: &str) -> String {
        self.graphql(
            MESSAGES_QUERY,
            &format!("(conversationUrn:{})", encode(conversation)),
        )
    }

    /// The page of messages sent before `before`, in milliseconds since 1970.
    pub fn messages_before(&self, conversation: &str, before: i64) -> String {
        let variables = format!(
            "(deliveredAt:{before},conversationUrn:{},countBefore:{PAGE_SIZE},countAfter:0)",
            encode(conversation)
        );
        self.graphql(OLDER_MESSAGES_QUERY, &variables)
    }

    pub fn send_message(&self) -> String {
        format!(
            "{}/voyager/api/voyagerMessagingDashMessengerMessages?action=createMessage",
            self.base
        )
    }

    /// Whether `url` is on LinkedIn's own site, where the session's cookies go. Photos and files on LinkedIn's media
    /// servers have signed addresses and get no cookies.
    pub fn is_own(&self, url: &str) -> bool {
        url.strip_prefix(&self.base)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    }

    fn graphql(&self, query: &str, variables: &str) -> String {
        format!(
            "{}{GRAPHQL}?queryId={query}&variables={variables}",
            self.base
        )
    }
}

/// `text` with everything but letters, digits and `-_.~` percent-encoded, as LinkedIn wants the URNs in `variables`.
pub fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urns_are_encoded_inside_the_variables() {
        let at = Addresses {
            base: "https://l.test".into(),
        };
        assert_eq!(
            at.conversations("urn:li:fsd_profile:A1"),
            "https://l.test/voyager/api/voyagerMessagingGraphQL/graphql?queryId=messengerConversations.0d5e6781bbee71c3e51c8843c6519f48&variables=(mailboxUrn:urn%3Ali%3Afsd_profile%3AA1)"
        );
        assert!(at.messages_before("urn:li:msg_conversation:(a,2-b==)", 5).contains("(deliveredAt:5,conversationUrn:urn%3Ali%3Amsg_conversation%3A%28a%2C2-b%3D%3D%29,countBefore:20,countAfter:0)"));
    }

    #[test]
    fn only_linkedins_own_addresses_get_the_cookies() {
        let at = Addresses {
            base: "https://l.test".into(),
        };
        assert!(at.is_own("https://l.test/dms/file"));
        assert!(!at.is_own("https://l.test.evil/dms/file"));
        assert!(!at.is_own("https://media.l.test/photo"));
    }
}
