use super::*;

/// A folder of its own, with a stand-in for osascript that writes its arguments to `arguments` and `exits` with a code.
fn stand_in(says: &str, exits: i32) -> (std::path::PathBuf, std::path::PathBuf) {
    let folder = std::env::temp_dir().join(format!("harness-send-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&folder).unwrap();
    let program = folder.join("osascript");
    std::fs::write(&program, format!("#!/bin/sh\nfor a in \"$@\"; do printf '%s\\n' \"$a\"; done > \"$(dirname \"$0\")/arguments\"\necho '{says}' >&2\nexit {exits}\n")).unwrap();
    std::fs::set_permissions(&program, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    (program, folder)
}

#[test]
fn the_text_and_chat_id_are_arguments_after_the_script() {
    let (osascript, folder) = stand_in("", 0);
    let text = "-e \"quoted\" & end tell";
    assert_eq!(send(&osascript, &folder, "iMessage;+;chat123", text), Ok(()));
    let script = folder.join("send-reply.applescript");
    let arguments = std::fs::read_to_string(folder.join("arguments")).unwrap();
    assert_eq!(arguments, format!("{}\n{text}\niMessage;+;chat123\n", script.display()));
    assert_eq!(std::fs::read_to_string(script).unwrap(), SCRIPT);
}

#[test]
fn a_refused_automation_permission_is_told_apart() {
    let (osascript, folder) = stand_in("execution error: Not authorized to send Apple events to Messages. (-1743)", 1);
    assert_eq!(send(&osascript, &folder, "iMessage;-;+447700900111", "Hi"), Err(SendError::NotAllowed));
    assert!(SendError::NotAllowed.to_text().contains("System Settings"));
}

#[test]
fn other_errors_say_what_went_wrong() {
    assert_eq!(error_in("Can’t get chat id \"x\". (-1728)"), SendError::Other("Messages does not have this chat any more. Reply in the Messages app.".into()));
    assert_eq!(error_in("something else\n"), SendError::Other("Messages did not send the reply: something else".into()));
}
