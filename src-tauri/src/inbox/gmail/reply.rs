//! Writing a reply as an email for Gmail to send. Gmail adds who it is from and its date.

use crate::git::base64;
use super::super::email::{Email, Person};

/// The most bytes of a name or subject in one encoded word, which may be 75 characters long.
const ENCODED_WORD: usize = 45;
/// The length of a line of the encoded text.
const LINE: usize = 76;

/// A reply with `text` to the sender of `to` only, or to everyone it went to.
pub fn write(to: &Email, text: &str, sender_only: bool) -> Result<String, String> {
    if to.reply_to.is_empty() {
        return Err("This email has no address to reply to.".into());
    }
    let mut headers = vec![format!("To: {}", addresses(&to.reply_to))];
    if !sender_only && !to.reply_all_cc.is_empty() {
        headers.push(format!("Cc: {}", addresses(&to.reply_all_cc)));
    }
    headers.push(format!("Subject: {}", words(&subject(&to.subject))));
    let answered = message_ids(&to.message_id);
    if !answered.is_empty() {
        headers.push(format!("In-Reply-To: {}", answered.join("\r\n ")));
        headers.push(format!("References: {}", [message_ids(&to.references), answered].concat().join("\r\n ")));
    }
    headers.extend(["MIME-Version: 1.0", "Content-Type: text/plain; charset=UTF-8", "Content-Transfer-Encoding: base64"].map(String::from));
    Ok(format!("{}\r\n\r\n{}\r\n", headers.join("\r\n"), wrapped(&base64(text.replace("\r\n", "\n").replace('\n', "\r\n").as_bytes()))))
}

fn subject(answered: &str) -> String {
    if answered.to_lowercase().starts_with("re:") {
        answered.to_string()
    } else {
        format!("Re: {answered}")
    }
}

fn addresses(people: &[Person]) -> String {
    let one = |p: &Person| if p.name.is_empty() { format!("<{}>", p.address) } else { format!("{} <{}>", encoded(&p.name), p.address) };
    people.iter().map(one).collect::<Vec<_>>().join(",\r\n ")
}

/// `text` as it is when that is safe in a header, or encoded.
fn words(text: &str) -> String {
    let plain = text.len() < 200 && text.chars().all(|c| c == ' ' || c.is_ascii_graphic()) && !text.contains("=?");
    if plain { text.to_string() } else { encoded(text) }
}

/// `text` as encoded words, so that nothing in it can end its header.
fn encoded(text: &str) -> String {
    let mut pieces = vec![String::new()];
    for c in text.chars() {
        if pieces.last().is_some_and(|piece| piece.len() + c.len_utf8() > ENCODED_WORD) {
            pieces.push(String::new());
        }
        pieces.last_mut().expect("starts with one").push(c);
    }
    pieces.iter().map(|piece| format!("=?UTF-8?B?{}?=", base64(piece.as_bytes()))).collect::<Vec<_>>().join("\r\n ")
}

/// The ids in a Message-ID or References header, each `<…>`.
fn message_ids(header: &str) -> Vec<&str> {
    header.split_whitespace().filter(|id| id.starts_with('<') && id.ends_with('>')).collect()
}

fn wrapped(base64: &str) -> String {
    let lines: Vec<&str> = base64.as_bytes().chunks(LINE).filter_map(|line| std::str::from_utf8(line).ok()).collect();
    lines.join("\r\n")
}
