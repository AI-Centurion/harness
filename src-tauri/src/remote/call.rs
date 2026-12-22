//! Running a window command for a phone or an invited person.

use super::*;

/// Runs a command for a tunnel, if its access label (access.rs `LABELS`) allows it for this caller and, for a guest,
/// it is about one of their chats or the projects in them (guest.rs). For Read and Guest access the command is given
/// `caller`, who is calling; for full access it gets none, meaning the owner. The answer is JSON, or `raw` bytes.
pub(super) async fn call(app: &AppHandle, who: &Who, cmd: &str, body: &[u8]) -> Msg {
    let db = app.state::<Db>();
    let prepared = with_db(&db, |c| {
        Ok(prepare_call(
            c,
            who,
            cmd,
            body,
            crate::commands::files::with_worktrees,
        ))
    });
    let args = match prepared {
        Ok(Ok(Prepared::Run(args))) => args,
        Ok(Ok(Prepared::Skip)) => return answered(StatusCode::OK, serde_json::json!({}), "null"),
        Ok(Err((status, e))) => return failed(status, &e),
        Err(e) => return failed(StatusCode::INTERNAL_SERVER_ERROR, &e),
    };
    match invoke(app, cmd.to_string(), args).await {
        Ok(InvokeResponse::Ok(InvokeResponseBody::Json(json))) => {
            match with_db(&db, |c| guest_answer(c, who, cmd, json)) {
                Ok(json) => answered(StatusCode::OK, serde_json::json!({}), json),
                Err(e) => failed(StatusCode::INTERNAL_SERVER_ERROR, &e),
            }
        }
        Ok(InvokeResponse::Ok(InvokeResponseBody::Raw(bytes))) => {
            answered(StatusCode::OK, serde_json::json!({ "raw": true }), bytes)
        }
        Ok(InvokeResponse::Err(e)) => answered(
            StatusCode::BAD_REQUEST,
            serde_json::json!({}),
            e.0.to_string(),
        ),
        Err((status, e)) => failed(status, &e),
    }
}

/// What `call` does with a command before running it.
#[derive(Debug, PartialEq)]
pub(super) enum Prepared {
    /// Run it with these arguments.
    Run(serde_json::Value),
    /// Answer null without running it.
    Skip,
}

/// Decides whether `cmd` may run for `who` with the arguments in `body`, from the database as it is now, and gives
/// the arguments it runs with. `worktrees`: folders with their repositories' working trees added.
pub(super) fn prepare_call(
    c: &Connection,
    who: &Who,
    cmd: &str,
    body: &[u8],
    worktrees: impl Fn(Vec<String>) -> Vec<String>,
) -> Result<Prepared, (StatusCode, String)> {
    match access::verdict(cmd, who.access) {
        Verdict::Run => {}
        Verdict::Skip => return Ok(Prepared::Skip),
        Verdict::Refuse(e) => return Err((StatusCode::FORBIDDEN, e)),
    }
    let mut args: serde_json::Value =
        serde_json::from_slice(body).map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;
    name_caller(&mut args, who).map_err(|e| (StatusCode::BAD_REQUEST, e))?;
    if who.access == Access::Guest {
        crate::guest::check(c, &guest_login(who), cmd, &args, worktrees)
            .map_err(|e| (StatusCode::FORBIDDEN, e))?;
    }
    Ok(Prepared::Run(args))
}

pub(super) fn guest_login(who: &Who) -> String {
    who.peer.key.clone()
}

/// A command's answer as `who` gets it: for a guest a list keeps only what they may read (guest.rs `filter`).
pub(super) fn guest_answer(
    c: &Connection,
    who: &Who,
    cmd: &str,
    json: String,
) -> Result<String, String> {
    if who.access != Access::Guest || crate::guest::scope(cmd) != crate::guest::Scope::List {
        return Ok(json);
    }
    let mut answer: serde_json::Value = serde_json::from_str(&json).map_err(|e| e.to_string())?;
    crate::guest::filter(c, &guest_login(who), cmd, &mut answer)?;
    Ok(answer.to_string())
}

/// Sets `caller` in a command's arguments to who is calling with Read or Guest access, and takes it out for full
/// access, so nobody can name a caller themselves.
pub(super) fn name_caller(args: &mut serde_json::Value, who: &Who) -> Result<(), String> {
    let Some(map) = args.as_object_mut() else {
        return Err("The arguments must be a JSON object.".into());
    };
    map.remove("caller");
    if matches!(who.access, Access::Read | Access::Guest) {
        let caller = Caller {
            login: who.peer.key.clone(),
            name: who.peer.name.clone(),
        };
        map.insert(
            "caller".into(),
            serde_json::to_value(caller).map_err(|e| e.to_string())?,
        );
    }
    Ok(())
}
