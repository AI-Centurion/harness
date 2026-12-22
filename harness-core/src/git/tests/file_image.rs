use super::*;

const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 1, 2, 3];
const OID: &str = "4d7a214614ab2935c943f9e0ff69d22eadbb8f32b1258daaa5e2ca24d17e2393";

fn pointer(oid: &str) -> String {
    format!("version https://git-lfs.github.com/spec/v1\noid sha256:{oid}\nsize 7\n")
}

#[test]
fn is_image_path_takes_the_shown_types_in_any_case() {
    for p in ["a.png", "b/C.JPG", "d.jpeg", "e.gif", "f.webp", "g.SVG"] {
        assert!(is_image_path(p), "{p}");
    }
    for p in ["a.bmp", "png", "a.png.txt", "a.md"] {
        assert!(!is_image_path(p), "{p}");
    }
}

#[test]
fn image_data_url_reads_svg_by_name_and_others_by_their_bytes() {
    let svg = b"<?xml version=\"1.0\"?><svg xmlns=\"http://www.w3.org/2000/svg\"/>";
    assert_eq!(
        image_data_url("logo.svg", svg).unwrap(),
        format!("data:image/svg+xml;base64,{}", base64(svg))
    );
    assert_eq!(
        image_data_url("logo.svg", b"plain").unwrap_err(),
        "The file is not an SVG image."
    );
    assert_eq!(
        image_data_url("shot.png", PNG).unwrap(),
        format!("data:image/png;base64,{}", base64(PNG))
    );
    // The bytes, not the name, give the type of any other image.
    assert!(image_data_url("shot.png", svg).is_err());
    assert_eq!(
        image_data_url("big.png", &vec![0; IMAGE_MAX + 1]).unwrap_err(),
        "The image is larger than 10 MB."
    );
}

#[test]
fn lfs_oid_reads_only_a_pointer() {
    assert_eq!(lfs_oid(pointer(OID).as_bytes()), Some(OID));
    assert_eq!(lfs_oid(pointer("short").as_bytes()), None);
    assert_eq!(lfs_oid(PNG), None);
    assert_eq!(lfs_oid(b"oid sha256:4d7a"), None);
}

#[test]
fn a_commits_image_is_read_here_and_an_lfs_pointer_from_the_lfs_store() {
    let dir = repo("file-image-local");
    std::fs::write(dir.join("shot.png"), PNG).unwrap();
    std::fs::write(dir.join("lfs.png"), pointer(OID)).unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-qm", "images"]);
    let head = git(&dir, &["rev-parse", "HEAD"]);
    // No GitHub remote: an answer can only come from the local repository.
    assert_eq!(
        pull_request_file_image(&dir, &head, "shot.png").unwrap(),
        format!("data:image/png;base64,{}", base64(PNG))
    );
    assert_eq!(
        pull_request_file_image(&dir, &head, "lfs.png").unwrap_err(),
        "This Git LFS image has not been downloaded here."
    );
    let store = dir
        .join(".git/lfs/objects")
        .join(&OID[..2])
        .join(&OID[2..4]);
    std::fs::create_dir_all(&store).unwrap();
    std::fs::write(store.join(OID), PNG).unwrap();
    assert_eq!(
        pull_request_file_image(&dir, &head, "lfs.png").unwrap(),
        format!("data:image/png;base64,{}", base64(PNG))
    );
    // A branch name is never read here.
    assert!(pull_request_file_image(&dir, "main", "shot.png").is_err());
    assert_eq!(lfs_resolved(&dir, PNG.to_vec()).unwrap(), PNG);
}
