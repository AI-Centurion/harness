use super::super::format::readable;

fn names(id: &str) -> String {
    match id {
        "U1" => "will".into(),
        other => other.into(),
    }
}

#[test]
fn mentions_channels_and_links_read_as_plain_text() {
    let text = "<@U1> ask <!subteam^S9|@engineer> in <#C1|general> or <#C2>, see <https://x.dev/a|the doc> and <https://y.dev>";
    assert_eq!(
        readable(text, &mut names),
        "@will ask @engineer in #general or #C2, see the doc (https://x.dev/a) and https://y.dev"
    );
}

#[test]
fn a_link_whose_label_repeats_its_address_reads_as_the_address() {
    assert_eq!(
        readable(
            "<https://x.dev/|x.dev> <mailto:a@b.co|a@b.co> <https://x.dev/a|https://x.dev/a>",
            &mut names
        ),
        "https://x.dev/ a@b.co https://x.dev/a"
    );
}

#[test]
fn here_channel_and_escapes() {
    assert_eq!(
        readable("<!here> a &lt;b&gt; &amp;amp; <!subteam^S9>", &mut names),
        "@here a <b> &amp; @S9"
    );
}

#[test]
fn an_unclosed_bracket_stays() {
    assert_eq!(
        readable("1 &lt; 2 and <oops", &mut names),
        "1 < 2 and <oops"
    );
}
