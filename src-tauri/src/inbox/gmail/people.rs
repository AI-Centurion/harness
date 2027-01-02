//! The people an email's headers name.

use super::super::email::Person;

/// The people in an address header, such as `"Lee, Sam" <sam@oak.example>, maria@oak.example`. `own`: the user's
/// addresses. A group's name and what is no address are left out.
pub fn in_header(header: &str, own: &[String]) -> Vec<Person> {
    entries(header).into_iter().filter_map(|entry| person(&entry, own)).collect()
}

/// Splits the header at its commas and semicolons, except those inside quotes or angle brackets.
fn entries(header: &str) -> Vec<String> {
    let (mut entries, mut entry, mut quoted, mut escaped) = (Vec::new(), String::new(), false, false);
    for c in header.chars() {
        if matches!(c, ',' | ';') && !quoted && !(entry.contains('<') && !entry.contains('>')) {
            entries.push(std::mem::take(&mut entry));
            continue;
        }
        if c == '"' && !escaped {
            quoted = !quoted;
        }
        escaped = c == '\\' && !escaped;
        entry.push(c);
    }
    entries.push(entry);
    entries
}

fn person(entry: &str, own: &[String]) -> Option<Person> {
    let (name, address) = match entry.rsplit_once('<') {
        Some((name, address)) => (unquoted(name), address.split('>').next().unwrap_or_default().trim()),
        // A group's first member follows its name and a colon.
        None => (String::new(), entry.rsplit(':').next().unwrap_or_default().trim()),
    };
    // A space or a line break would let the address add to a header when it is replied to.
    if !address.contains('@') || address.contains(|c: char| c.is_whitespace() || c.is_control()) {
        return None;
    }
    let me = own.iter().any(|a| a.eq_ignore_ascii_case(address));
    Some(Person { name: if name.eq_ignore_ascii_case(address) { String::new() } else { name }, address: address.to_string(), me })
}

fn unquoted(name: &str) -> String {
    let name = name.trim();
    match name.strip_prefix('"').and_then(|n| n.strip_suffix('"')) {
        Some(inside) => inside.replace("\\\"", "\"").replace("\\\\", "\\"),
        None => name.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::in_header;

    fn read(header: &str) -> Vec<(String, String, bool)> {
        in_header(header, &["will@acme.test".into()]).into_iter().map(|p| (p.name, p.address, p.me)).collect()
    }

    #[test]
    fn reads_names_and_addresses_and_knows_the_user() {
        let sam = ("Lee, Sam".to_string(), "sam@oak.test".to_string(), false);
        assert_eq!(read("\"Lee, Sam\" <sam@oak.test>, Will@acme.test"), [sam, (String::new(), "Will@acme.test".into(), true)]);
        assert_eq!(read("maria@oak.test <maria@oak.test>")[0].0, "");
        assert_eq!(read("\"Sam \\\"S\\\" Lee\" <sam@oak.test>")[0].0, "Sam \"S\" Lee");
    }

    #[test]
    fn leaves_out_what_is_no_address() {
        assert!(read("Undisclosed recipients:;").is_empty());
        assert!(read("").is_empty());
        assert!(read("Sam <sam@oak.test\r\nBcc: x@y.test>").is_empty());
        assert_eq!(read("Team: sam@oak.test, maria@oak.test;").len(), 2);
    }
}
