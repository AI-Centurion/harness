//! File formats by MIME type (PROTOCOL.md 12.2), and the kind of message Harness shows for each.

/// The formats with exactly one MIME type, or the first of several.
const FORMATS: [(i64, &str); 35] = [
    (1, "image/jpeg"),
    (2, "image/jpg"),
    (3, "image/png"),
    (4, "image/gif"),
    (5, "image/wbmp"),
    (6, "image/bmp"),
    (6, "image/x-ms-bmp"),
    (8, "video/mp4"),
    (9, "video/3gpp2"),
    (10, "video/3gpp"),
    (11, "video/webm"),
    (12, "video/x-matroska"),
    (14, "audio/aac"),
    (15, "audio/amr"),
    (16, "audio/mp3"),
    (17, "audio/mpeg"),
    (18, "audio/mpg"),
    (19, "audio/mp4"),
    (20, "audio/mp4-latm"),
    (21, "audio/3gpp"),
    (22, "audio/ogg"),
    (24, "text/vcard"),
    (25, "application/pdf"),
    (26, "text/plain"),
    (27, "text/html"),
    (28, "application/msword"),
    (
        29,
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
    ),
    (
        30,
        "application/vnd.openxmlformats-officedocument.presentationml.presentation",
    ),
    (31, "application/vnd.ms-powerpoint"),
    (
        32,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
    ),
    (33, "application/vnd.ms-excel"),
    (34, "application/vnd.android.package-archive"),
    (35, "application/zip"),
    (36, "application/java-archive"),
    (40, "text/calendar"),
];

/// The format to send a file of `mime` as: its own, or the "other" format of its main type.
pub fn format_for_mime(mime: &str) -> i64 {
    let mime = mime.to_ascii_lowercase();
    if let Some((format, _)) = FORMATS.iter().find(|(_, m)| *m == mime) {
        return *format;
    }
    match mime.split('/').next().unwrap_or_default() {
        "image" => 7,
        "video" => 13,
        "audio" => 23,
        "text" if mime == "text/x-calendar" => 38,
        "text" => 26,
        "application" => 37,
        _ => 0,
    }
}

/// The MIME type of a received `format`, when the file does not give its own.
pub fn mime_for_format(format: i64) -> &'static str {
    match format {
        7 => "image/*",
        13 => "video/*",
        23 => "audio/*",
        38 | 39 | 41 => "text/x-calendar",
        42 => "text/calendar",
        _ => FORMATS
            .iter()
            .find(|(f, _)| *f == format)
            .map(|(_, mime)| *mime)
            .unwrap_or("application/octet-stream"),
    }
}

/// image, video, audio or document, as Harness shows it.
pub fn message_kind_for_mime(mime: &str) -> &'static str {
    match mime.split('/').next().unwrap_or_default() {
        "image" => "image",
        "video" => "video",
        "audio" => "audio",
        _ => "document",
    }
}

/// The MIME type of a file to send, from its name, else its first bytes.
pub fn mime_for_file(file_name: &str, content: &[u8]) -> String {
    let extension = file_name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    let by_name = match extension.as_str() {
        "jpg" | "jpeg" => Some("image/jpeg"),
        "png" => Some("image/png"),
        "gif" => Some("image/gif"),
        "mp4" => Some("video/mp4"),
        "pdf" => Some("application/pdf"),
        "txt" => Some("text/plain"),
        "vcf" => Some("text/vcard"),
        _ => None,
    };
    by_name
        .map(String::from)
        .or_else(|| infer::get(content).map(|t| t.mime_type().to_string()))
        .unwrap_or_else(|| "application/octet-stream".into())
}
