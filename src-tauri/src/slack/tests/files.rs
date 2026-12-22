use super::super::files::{download, download_config, send_config};
use super::super::images::media_type;
use super::super::post::{escape, name};

#[test]
fn a_download_sends_the_token_only_to_slacks_file_host_over_https_within_the_attachment_limit() {
    assert_eq!(
        download_config("xoxp-1", "https://files.slack.com/files-pri/T1-F1/chart.png"),
        "url = \"https://files.slack.com/files-pri/T1-F1/chart.png\"\nproto = \"=https\"\nmax-time = 60\nmax-filesize = 10485760\nsilent\nfail\nheader = \"Authorization: Bearer xoxp-1\"\n"
    );
    for url in [
        "https://evil.example/files.slack.com/",
        "http://files.slack.com/F1",
        "https://files.slack.com.evil.example/F1",
    ] {
        assert_eq!(
            download("xoxp-1", url).unwrap_err(),
            "This image is not on Slack's file host.",
            "{url}"
        );
    }
}

#[test]
fn an_upload_sends_the_files_bytes_with_no_token() {
    assert_eq!(
        send_config("https://files.slack.com/upload/v1/abc", "/data/at \"tachments\"/a.png"),
        "url = \"https://files.slack.com/upload/v1/abc\"\nproto = \"=https\"\nmax-time = 120\nsilent\nfail\ndata-binary = \"@/data/at \\\"tachments\\\"/a.png\"\n"
    );
}

#[test]
fn a_reply_escapes_slacks_markup_so_what_the_user_typed_is_posted_as_typed() {
    assert_eq!(escape("a <@U1> & <b>"), "a &lt;@U1&gt; &amp; &lt;b&gt;");
    assert_eq!(escape("&lt;"), "&amp;lt;");
}

#[test]
fn a_posted_image_is_named_after_its_saved_file() {
    assert_eq!(name("/data/attachments/1f2e.png"), "1f2e.png");
    assert_eq!(name("/"), "image");
}

#[test]
fn a_cached_images_media_type_comes_from_its_extension() {
    let types: Vec<_> = ["a.png", "a.gif", "a.webp", "a.jpg", "png"]
        .iter()
        .map(|p| media_type(p))
        .collect();
    assert_eq!(
        types,
        [
            "image/png",
            "image/gif",
            "image/webp",
            "image/jpeg",
            "image/png"
        ]
    );
    assert_eq!(media_type("a.png.jpg"), "image/jpeg");
}
