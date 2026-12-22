//! The color theme (styles/01-base.css and the `[data-theme]` blocks after it), saved at once by Settings' Theme
//! picker, so it recolors the app while Settings is open.

use super::*;

/// The setting key of the theme.
pub(super) const THEME: &str = "theme";
/// The themes the styles define, the default first (src/settings/theme.ts THEMES).
pub(super) const THEMES: &[&str] = &["dark", "light", "solarized", "ember", "contrast"];

/// The saved theme; the default when never saved or saved as a theme this version does not have.
pub(super) fn read_theme(c: &Connection) -> Result<String, String> {
    Ok(db::get_setting(c, THEME)?
        .filter(|t| THEMES.contains(&t.as_str()))
        .unwrap_or_else(|| THEMES[0].into()))
}

/// Saves `theme`, refusing one the styles do not define.
pub(super) fn save_theme(c: &Connection, theme: &str) -> Result<(), String> {
    if !THEMES.contains(&theme) {
        return Err(format!(
            "Unknown theme \"{theme}\"; it must be one of {}.",
            THEMES.join(", ")
        ));
    }
    db::set_setting(c, THEME, theme)
}

#[tauri::command(async)]
pub(crate) fn set_theme(db: State<Db>, theme: String) -> Result<(), String> {
    with_db(&db, |c| save_theme(c, &theme))
}
