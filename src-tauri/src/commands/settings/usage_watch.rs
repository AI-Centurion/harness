//! Each account's usage, and the watcher that measures it.

use super::*;

/// One account's limits for the sidebar footer: (percent used, reset time) for the five-hour window, then the weekly
/// one; None for a window not reported yet or already reset.
#[derive(serde::Serialize)]
pub(crate) struct AccountUsage {
    account: String,
    windows: [Option<(f64, u64)>; 2],
    /// The account Automatic starts new sessions on now.
    active: bool,
    /// On the active account, when Automatic last changed to it, in seconds since 1970; None when it has not.
    changed_at: Option<u64>,
    /// Why the account cannot be selected for Automatic in the sidebar; None when it can.
    unselectable_reason: Option<String>,
}

/// Every Claude account in Automatic's order, paused ones too, the main login first, with its last reported usage.
/// DeepSeek accounts have no Claude limits, so none is listed, except the one Automatic is on, with no figures.
#[tauri::command(async)]
pub(crate) fn account_usage(db: State<Db>) -> Result<Vec<AccountUsage>, String> {
    let now = usage::now();
    with_db(&db, |c| {
        let automatic = accounts::automatic_account(c, now)?;
        let mut names = accounts::claude_order(c)?;
        if !names.contains(&automatic.name) {
            names.push(automatic.name.clone());
        }
        names
            .into_iter()
            .map(|account| {
                let w = usage::windows(c, &account)?;
                let pick = |name: &str| w.iter().find(|x| x.2 == name && x.1 > now).map(|x| (x.0, x.1));
                let active = account == automatic.name;
                Ok(AccountUsage {
                    windows: [pick("five-hour"), pick("weekly")],
                    active,
                    changed_at: automatic.changed_at.filter(|_| active),
                    unselectable_reason: accounts::unselectable_reason(c, &account, now)?,
                    account,
                })
            })
            .collect()
    })
}

/// usage.rs's folder of what each session's hooks record: failed turns, turn ends, compactions and context windows.
pub(crate) fn usage_dir(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(data_dir(app)?.join("usage"))
}

/// Every minute, each project's share of its account's usage limits, for `list_projects` (see `usage::shares`), and the
/// account Automatic is on, so a change is recorded and a selection at its switch threshold forgotten while the window
/// is hidden.
pub(crate) fn watch_usage(app: AppHandle) {
    std::thread::spawn(move || {
        let mut scans = std::collections::HashMap::new();
        loop {
            let _ = measure_usage(&app, &mut scans);
            if let Err(e) = with_db(&app.state::<Db>(), |c| accounts::automatic_account(c, usage::now())) {
                eprintln!("usage: {e}");
            }
            if let Err(e) = queue::move_off_limits(&app) {
                eprintln!("usage: {e}");
            }
            std::thread::sleep(std::time::Duration::from_secs(60));
        }
    });
}

pub(super) fn measure_usage(app: &AppHandle, scans: &mut std::collections::HashMap<PathBuf, usage::Scan>) -> Result<(), String> {
    let projects = with_db(&app.state::<Db>(), |c| db::list_projects(c, false))?;
    let home = home(app)?;
    let claude = home.join(".claude");
    let list: Vec<_> = projects
        .iter()
        .map(|p| {
            // The account it is set to, Automatic as the main login.
            let account = p.choice().filter(|a| *a != accounts::AUTO).map(String::from);
            let own = workspace::root(&home).join(&p.id).to_string_lossy().into_owned();
            // The project's first folder and its own one.
            // shortcut: all of a folder's conversations count, those started outside Harness and other projects' in a shared first folder included; add the workers' working trees if the bars read low.
            let first = p.project_contexts.first().map(|f| f.path.clone());
            // Triagers run in the first folder's triage copy (queue.rs `triage_folder`).
            let copy = first.as_ref().map(|f| crate::git::triage_copy(&home, std::path::Path::new(f)).to_string_lossy().into_owned());
            let folders = first.into_iter().chain(copy).chain([own]).map(|f| sessions::records_dir(&claude, &f)).collect();
            (p.id.clone(), account.unwrap_or_else(|| accounts::MAIN.into()), folders)
        })
        .collect();
    let windows = with_db(&app.state::<Db>(), |c| list.iter().map(|p| Ok((p.1.clone(), usage::windows(c, &p.1)?))).collect())?;
    let shares = usage::shares(&windows, scans, &list);
    *usage::SHARES.lock().map_err(|e| e.to_string())? = shares;
    Ok(())
}
