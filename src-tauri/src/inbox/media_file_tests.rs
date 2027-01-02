use super::*;

/// A downloaded file without an ending, in a folder of its own.
fn downloaded(bytes: &[u8]) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("harness-media-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("123456");
    std::fs::write(&file, bytes).unwrap();
    file
}

#[test]
fn a_file_gets_the_ending_of_its_type_each_time_it_is_opened() {
    let file = downloaded(b"photo");
    for _ in 0..2 {
        let ready = ready_to_open(&file, "image/png", "holiday.jpeg").unwrap();
        assert_eq!((ready.path, ready.mime.as_str()), (file.with_extension("png"), "image/png"));
    }
    let ready = ready_to_open(&file, "application/pdf", "Lease v3.PDF").unwrap();
    assert_eq!(std::fs::read(&ready.path).unwrap(), b"photo");
    assert_eq!(ready.path, file.with_extension("pdf"));
}

#[test]
fn a_file_whose_name_has_no_plain_ending_keeps_its_own() {
    let file = downloaded(b"data");
    for name in ["", "lease", "lease.a b", "lease.muchtoolong"] {
        assert_eq!(ready_to_open(&file, "application/octet-stream", name).unwrap().path, file);
    }
}

#[cfg(target_os = "macos")]
#[test]
fn a_heic_photo_opens_as_jpeg() {
    let icon = Path::new(env!("CARGO_MANIFEST_DIR")).join("icons/32x32.png");
    let file = downloaded(b"");
    let made = Command::new("/usr/bin/sips").args(["-s", "format", "heic"]).arg(icon).arg("--out").arg(&file).output().unwrap();
    assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stderr));
    for (mime, name) in [("image/heic", "photo"), ("application/octet-stream", "IMG_0135.HEIC")] {
        let ready = ready_to_open(&file, mime, name).unwrap();
        assert_eq!(ready.mime, "image/jpeg");
        assert!(std::fs::read(&ready.path).unwrap().starts_with(&[0xff, 0xd8]));
    }
}

#[cfg(target_os = "macos")]
#[test]
fn a_heic_photo_that_cannot_be_read_gives_an_error() {
    assert!(ready_to_open(&downloaded(b"not a photo"), "image/heic", "IMG_0135.heic").is_err());
}
