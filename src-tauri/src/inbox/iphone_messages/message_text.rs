//! A message's text. Recent macOS often leaves the `text` column empty and keeps the text only in `attributedBody`: an
//! NSAttributedString in Apple's typedstream format, where the plain text is the first string after the `NSString`
//! class name.

/// Where an attachment sits in the text; the attachment shows on its own.
const ATTACHMENT_MARK: char = '\u{fffc}';

/// The text of a message, from `text`, or from `attributed_body` when that is empty.
pub fn text_of(text: Option<String>, attributed_body: Option<Vec<u8>>) -> String {
    let text = text.filter(|t| !t.trim().is_empty()).or_else(|| attributed_body.as_deref().and_then(text_in_attributed_body)).unwrap_or_default();
    text.replace(ATTACHMENT_MARK, "").trim().to_string()
}

fn text_in_attributed_body(body: &[u8]) -> Option<String> {
    const CLASS: &[u8] = b"NSString";
    let after_class = body.windows(CLASS.len()).position(|w| w == CLASS)? + CLASS.len();
    let rest = &body[after_class..];
    // A few bytes of class information, then `+`, which starts a string of bytes, then its length.
    let plus = rest.iter().take(16).position(|&b| b == b'+')?;
    let (length, start) = length_at(rest, plus + 1)?;
    let bytes = rest.get(start..start.checked_add(length)?)?;
    Some(String::from_utf8_lossy(bytes).into_owned())
}

/// A typedstream number at `at`: one byte below 0x80, or a mark that two or four little-endian bytes follow. The number
/// and where what follows it starts.
fn length_at(bytes: &[u8], at: usize) -> Option<(usize, usize)> {
    let little_endian = |size: usize| {
        let number = bytes.get(at + 1..at + 1 + size)?;
        Some((number.iter().rev().fold(0usize, |n, &b| n << 8 | b as usize), at + 1 + size))
    };
    match *bytes.get(at)? {
        0x81 => little_endian(2),
        0x82 => little_endian(4),
        small if small < 0x80 => Some((small as usize, at + 1)),
        _ => None,
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// An attributedBody as Messages writes one, around `text` whose length takes `length`.
    pub fn attributed_body(text: &str, length: &[u8]) -> Vec<u8> {
        let mut body = b"\x04\x0bstreamtyped\x81\xe8\x03\x84\x01@\x84\x84\x84\x12NSAttributedString\x00\x84\x84\x08NSObject\x00\x85\x92\x84\x84\x84\x08NSString\x01\x94\x84\x01+".to_vec();
        body.extend_from_slice(length);
        body.extend_from_slice(text.as_bytes());
        body.extend_from_slice(b"\x86\x84\x02iI\x01\x05\x92\x84\x84\x84\x0cNSDictionary\x00");
        body
    }

    #[test]
    fn the_text_column_wins_when_it_has_text() {
        assert_eq!(text_of(Some("Hello".into()), Some(attributed_body("Other", &[5]))), "Hello");
    }

    #[test]
    fn an_empty_text_column_gives_the_text_in_the_attributed_body() {
        assert_eq!(text_of(None, Some(attributed_body("See you at 6 🙂", &[19]))), "See you at 6 🙂");
        assert_eq!(text_of(Some(" ".into()), Some(attributed_body("Hi", &[2]))), "Hi");
    }

    #[test]
    fn a_long_text_has_its_length_in_two_or_four_bytes() {
        let long = "a".repeat(300);
        assert_eq!(text_of(None, Some(attributed_body(&long, &[0x81, 0x2c, 0x01]))), long);
        assert_eq!(text_of(None, Some(attributed_body(&long, &[0x82, 0x2c, 0x01, 0, 0]))), long);
    }

    #[test]
    fn attachment_marks_are_left_out() {
        assert_eq!(text_of(Some("\u{fffc}Look at this".into()), None), "Look at this");
        assert_eq!(text_of(Some("\u{fffc}".into()), None), "");
    }

    #[test]
    fn a_body_that_cannot_be_read_gives_no_text() {
        assert_eq!(text_of(None, None), "");
        assert_eq!(text_of(None, Some(b"no string here".to_vec())), "");
        assert_eq!(text_of(None, Some(attributed_body("cut", &[200]))), "");
        assert_eq!(text_of(None, Some(attributed_body("short", &[0x81, 0xff, 0xff]))), "");
    }
}
