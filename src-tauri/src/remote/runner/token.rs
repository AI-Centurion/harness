//! The GitHub access token a runner is sent: one as it connects, and a new one before GitHub ends the last.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use super::*;
use crate::github_actions;

/// GitHub ends an installation token after an hour.
const RENEW_EVERY: Duration = Duration::from_secs(45 * 60);
const TRY_AGAIN: Duration = Duration::from_secs(30);

/// Tokens for the repository in `folder`, until the receiver is dropped.
pub(super) fn tokens(app: AppHandle, folder: PathBuf) -> mpsc::Receiver<String> {
    let (send, receive) = mpsc::channel(1);
    tokio::spawn(async move {
        loop {
            let (app, folder) = (app.clone(), folder.clone());
            let made = tokio::task::spawn_blocking(move || token(&app, &folder)).await;
            let wait = match made.map_err(|e| e.to_string()).and_then(|made| made) {
                Ok(token) => match send.send(token).await {
                    Ok(()) => RENEW_EVERY,
                    Err(_) => return,
                },
                Err(e) => {
                    eprintln!("remote: could not get a runner its GitHub token: {e}");
                    TRY_AGAIN
                }
            };
            tokio::select! {
                _ = tokio::time::sleep(wait) => {}
                _ = send.closed() => return,
            }
        }
    });
    receive
}

fn token(app: &AppHandle, folder: &std::path::Path) -> Result<String, String> {
    let app_id = with_db(&app.state::<Db>(), github_actions::app_id)?.ok_or("No GitHub App is set up in Settings.")?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|e| e.to_string())?.as_secs();
    github_actions::repository_token(&app_id, &github_actions::repository(folder)?, now)
}
