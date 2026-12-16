//! Each account's usage, and the watcher that measures it.

use super::*;

/// One Claude account's limits for the sidebar footer: (percent used, reset time) for the five-hour window, then the
/// weekly one; None for a window not reported yet or already reset.
#[derive(serde::Serialize)]
pub(crate) struct AccountUsage {
    account: String,
    windows: [Option<(f64, u64)>; 2],
    /// The account Automatic starts new sessions on now.
    active: bool,
}

/// Every Claude account in Automatic's order, paused ones too, the main login first, with its last reported usage.
/// DeepSeek accounts have no Claude limits, so none is listed.
#[tauri::command(async)]
pub(crate) fn account_usage(app: AppHandle, db: State<Db>) -> Result<Vec<AccountUsage>, String> {
    let usage = usage_dir(&app)?;
    let now = usage::now();
    let (order, active) =
        with_db(&db, |c| Ok((accounts::claude_order(c)?, accounts::pick(c, Some(accounts::AUTO), &usage)?)))?;
    Ok(order
        .into_iter()
        .map(|account| {
            let w = usage::windows(&usage, &account);
            let pick = |name: &str| w.iter().find(|x| x.2 == name && x.1 > now).map(|x| (x.0, x.1));
            AccountUsage { windows: [pick("five-hour"), pick("weekly")], active: account == active, account }
        })
        .collect())
}

/// Where usage.rs keeps each account's limits.
pub(crate) fn usage_dir(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(data_dir(app)?.join("usage"))
}

/// Every minute, each project's share of its account's usage limits, for `list_projects`; see `usage::shares`.
pub(crate) fn watch_usage(app: AppHandle) {
    std::thread::spawn(move || {
        let mut scans = std::collections::HashMap::new();
        loop {
            let _ = measure_usage(&app, &mut scans);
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
    let shares = usage::shares(&usage_dir(app)?, scans, &list);
    *usage::SHARES.lock().map_err(|e| e.to_string())? = shares;
    Ok(())
}
