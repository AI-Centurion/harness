//! Saving the rules from the Settings panel: the previous rules kept, and rules changed elsewhere left alone.

use super::*;

#[test]
fn edited_rules_keep_the_rules_they_replace() {
    let db = Mutex::new(memory_db());
    set(&db.lock().unwrap(), &[("rules", "Be brief.")]);
    let (result, dir) = Form { rules: "Keep it short.".into(), rules_before_edit: "Be brief.".into(), ..Form::new() }.save(&db);
    assert_eq!(result, Ok(()));
    let c = db.lock().unwrap();
    assert_eq!(setting(&c, "rules").as_deref(), Some("Keep it short."));
    assert_eq!(setting(&c, rules::PREVIOUS_RULES).as_deref(), Some("Be brief."));
    assert_eq!(std::fs::read_to_string(dir.join("rules.md")).unwrap(), "Keep it short.");
}

#[test]
fn a_panel_open_while_the_rules_changed_does_not_write_its_old_rules_back() {
    let db = Mutex::new(memory_db());
    // The panel loaded "Be brief."; an update at app start then saved "Keep it short.".
    set(&db.lock().unwrap(), &[("rules", "Keep it short."), (rules::PREVIOUS_RULES, "Be brief.")]);
    let form = Form { rules: "Be brief.".into(), rules_before_edit: "Be brief.".into(), chimes: false, ..Form::new() };
    let (result, dir) = form.save(&db);
    assert_eq!(result, Ok(()));
    let c = db.lock().unwrap();
    assert_eq!(setting(&c, "rules").as_deref(), Some("Keep it short."));
    assert_eq!(setting(&c, rules::PREVIOUS_RULES).as_deref(), Some("Be brief."));
    assert_eq!(setting(&c, CHIMES).as_deref(), Some("false"));
    assert!(!dir.join("rules.md").exists());
}
