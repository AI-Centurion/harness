//! What a failed request means for the session: LinkedIn ended it, wants a security check, wants Harness to slow
//! down, or something else went wrong.

use crate::http::HttpResponse;

use super::cookies::ends_session;

#[derive(Debug, Clone, PartialEq)]
pub enum Failure {
    /// The session is no longer valid: signed out on LinkedIn, expired, or ended by LinkedIn.
    SignedOut,
    /// LinkedIn wants the member to prove it is them before the session goes on.
    SecurityCheck,
    /// LinkedIn refused because of too many requests: 429, or its own 999.
    TooManyRequests,
    /// Anything else, as a reason for the user.
    Other(String),
}

impl Failure {
    /// What the user reads when the session cannot go on, or None when it can.
    pub fn ends_the_session(&self) -> Option<&'static str> {
        match self {
            Failure::SignedOut => Some("LinkedIn ended the session. Sign in again."),
            Failure::SecurityCheck => Some("LinkedIn asked for a security check. Sign in again."),
            _ => None,
        }
    }

    pub fn reason(&self) -> String {
        match self {
            Failure::TooManyRequests => "LinkedIn asked Harness to slow down.".into(),
            Failure::Other(why) => why.clone(),
            other => other.ends_the_session().unwrap_or_default().into(),
        }
    }
}

/// What `response` says went wrong, or None when it is an answer to read.
pub fn failure_of(response: &HttpResponse) -> Option<Failure> {
    if response.header_values("set-cookie").any(ends_session) {
        return Some(Failure::SignedOut);
    }
    let location = response.header("location").unwrap_or_default();
    match response.status {
        200..=299 => None,
        300..=399 if location.contains("/checkpoint") => Some(Failure::SecurityCheck),
        300..=399
            if ["/login", "/uas/login", "/authwall", "/signup"]
                .iter()
                .any(|page| location.contains(page)) =>
        {
            Some(Failure::SignedOut)
        }
        401 => Some(Failure::SignedOut),
        429 | 999 => Some(Failure::TooManyRequests),
        status => Some(Failure::Other(format!(
            "LinkedIn answered with error {status}."
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn response(status: u16, headers: &[(&str, &str)]) -> HttpResponse {
        let headers = headers
            .iter()
            .map(|(n, v)| (n.to_string(), v.to_string()))
            .collect();
        HttpResponse {
            status,
            headers,
            body: vec![],
        }
    }

    #[test]
    fn redirects_to_the_sign_in_or_a_check_say_what_linkedin_wants() {
        assert_eq!(failure_of(&response(200, &[])), None);
        assert_eq!(
            failure_of(&response(
                302,
                &[(
                    "Location",
                    "https://www.linkedin.com/checkpoint/challenge/x"
                )]
            )),
            Some(Failure::SecurityCheck)
        );
        assert_eq!(
            failure_of(&response(
                303,
                &[("location", "/uas/login?session_redirect=x")]
            )),
            Some(Failure::SignedOut)
        );
        assert_eq!(failure_of(&response(401, &[])), Some(Failure::SignedOut));
        assert_eq!(
            failure_of(&response(999, &[])),
            Some(Failure::TooManyRequests)
        );
        assert_eq!(
            failure_of(&response(500, &[])),
            Some(Failure::Other("LinkedIn answered with error 500.".into()))
        );
    }

    #[test]
    fn a_session_cookie_deleted_in_any_answer_ends_the_session() {
        let deleted = response(
            200,
            &[(
                "Set-Cookie",
                "li_at=delete me; Domain=.www.linkedin.com; Max-Age=0",
            )],
        );
        assert_eq!(failure_of(&deleted), Some(Failure::SignedOut));
    }
}
