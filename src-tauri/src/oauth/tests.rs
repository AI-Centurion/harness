use std::collections::HashMap;

use super::{authorize_url, callback, code, encode, pkce};

#[test]
fn the_challenge_is_the_rfc_7636_example() {
    // RFC 7636 appendix B.
    assert_eq!(pkce::challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk").unwrap(), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
}

#[test]
fn random_tokens_are_43_url_safe_characters_and_differ() {
    let (a, b) = (pkce::random_token().unwrap(), pkce::random_token().unwrap());
    assert_eq!(a.len(), 43);
    assert!(a.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
    assert_ne!(a, b);
}

#[test]
fn only_a_get_of_the_redirect_path_carries_a_query() {
    let q = callback::query("GET /slack?code=1.2%2B3&state=a+b HTTP/1.1", "/slack").unwrap();
    assert_eq!(q["code"], "1.2+3");
    assert_eq!(q["state"], "a b");
    assert_eq!(callback::query("GET /slack HTTP/1.1", "/slack"), Some(HashMap::new()));
    assert_eq!(callback::query("GET /slack HTTP/1.1", "/cloudflare"), None);
    assert_eq!(callback::query("GET /favicon.ico HTTP/1.1", "/slack"), None);
    assert_eq!(callback::query("POST /slack?code=1 HTTP/1.1", "/slack"), None);
    assert_eq!(callback::query("", "/slack"), None);
}

#[test]
fn the_authorize_url_encodes_each_value() {
    assert_eq!(authorize_url("https://x.test/auth", &[("a", "b c"), ("r", "http://l:1/p")]), "https://x.test/auth?a=b%20c&r=http%3A%2F%2Fl%3A1%2Fp");
    assert_eq!(encode("a-b._~Z9"), "a-b._~Z9");
}

fn answer(pairs: &[(&str, &str)]) -> HashMap<String, String> {
    pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

#[test]
fn the_code_is_taken_only_with_this_sign_ins_state() {
    assert_eq!(code("Slack", &answer(&[("code", "c"), ("state", "s")]), "s"), Ok("c".into()));
    assert!(code("Slack", &answer(&[("code", "c"), ("state", "other")]), "s").unwrap_err().contains("did not belong"));
    assert!(code("Slack", &answer(&[("code", "c")]), "s").is_err());
    assert_eq!(code("Cloudflare", &answer(&[("error", "access_denied"), ("state", "s")]), "s").unwrap_err(), "Cloudflare sign-in was cancelled on Cloudflare's page.");
    assert!(code("Slack", &answer(&[("error", "invalid_scope"), ("state", "s")]), "s").unwrap_err().contains("invalid_scope"));
    let refused = answer(&[("error", "request_forbidden"), ("error_description", "No CSRF value."), ("state", "s")]);
    assert_eq!(code("Cloudflare", &refused, "s").unwrap_err(), "Cloudflare did not sign you in: request_forbidden (No CSRF value.)");
    assert!(code("Slack", &answer(&[("state", "s")]), "s").unwrap_err().contains("without a code"));
}

#[test]
fn the_start_page_is_served_while_the_wait_goes_on() {
    use std::io::{Read, Write};
    static REDIRECT: callback::Redirect = callback::Redirect { service: "Test", activity: "setup", ports: &[53791, 53792, 53793], path: "/back" };
    let mut listener = callback::bind(&REDIRECT).unwrap();
    let start = listener.serve_start_page("/start", "<form>".into());
    let port: u16 = start.strip_prefix("http://localhost:").unwrap().strip_suffix("/start").unwrap().parse().unwrap();
    let get = move |target: &str| {
        let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(stream, "GET {target} HTTP/1.1\r\n\r\n").unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        answer
    };
    let browser = std::thread::spawn(move || (get("/start"), get("/favicon.ico"), get("/back?code=c")));
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    assert_eq!(listener.wait(deadline, || false).unwrap()["code"], "c");
    let (started, icon, back) = browser.join().unwrap();
    assert!(started.starts_with("HTTP/1.1 200") && started.ends_with("<form>"));
    assert!(icon.starts_with("HTTP/1.1 404"));
    assert!(back.contains("Test has answered"));
    assert_eq!(listener.wait(deadline, || true).unwrap_err(), "Test setup was cancelled.");
}
