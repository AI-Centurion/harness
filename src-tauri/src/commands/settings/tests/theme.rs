//! Reading and saving the color theme.

use super::*;

#[test]
fn the_theme_is_dark_until_one_is_saved() {
    let c = memory_db();
    assert_eq!(read_settings(&c).unwrap().theme, "dark");
}

#[test]
fn a_saved_theme_is_read_back() {
    let c = memory_db();
    save_theme(&c, "solarized").unwrap();
    assert_eq!(setting(&c, THEME).as_deref(), Some("solarized"));
    assert_eq!(read_settings(&c).unwrap().theme, "solarized");
}

#[test]
fn an_unknown_theme_is_refused_and_one_saved_by_another_version_reads_as_dark() {
    let c = memory_db();
    save_theme(&c, "light").unwrap();
    assert!(save_theme(&c, "neon").is_err());
    assert_eq!(
        read_theme(&c).unwrap(),
        "light",
        "the refused theme leaves the saved one"
    );
    set(&c, &[(THEME, "neon")]);
    assert_eq!(read_theme(&c).unwrap(), "dark");
}
