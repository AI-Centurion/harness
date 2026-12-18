//! Running a window command for a phone or an invited reader.

use super::*;

/// Runs a command for the phone, if its access label (access.rs `LABELS`) allows it for this caller and, for a guest,
/// it is about one of their chats or the projects in them (guest.rs). For Read and Guest access the command is given
/// `caller`, who is calling; for full access it gets none, meaning the owner.
pub(super) async fn call(
    State(s): State<Server>,
    Extension(who): Extension<Who>,
    Path(cmd): Path<String>,
    body: Bytes,
) -> Response {
    let db = s.app.state::<Db>();
    let prepared = with_db(&db, |c| {
        Ok(prepare_call(
            c,
            &who,
            &cmd,
            &body,
            crate::commands::files::with_worktrees,
        ))
    });
    let args = match prepared {
        Ok(Ok(Prepared::Run(args))) => args,
        Ok(Ok(Prepared::Skip)) => {
            return ([(CONTENT_TYPE, "application/json")], "null").into_response()
        }
        Ok(Err((status, e))) => return reply(status, &e),
        Err(e) => return reply(StatusCode::INTERNAL_SERVER_ERROR, &e),
    };
    match invoke(&s.app, cmd.clone(), args).await {
        Ok(InvokeResponse::Ok(InvokeResponseBody::Json(json))) => {
            let json = match with_db(&db, |c| guest_answer(c, &who, &cmd, json)) {
                Ok(json) => json,
                Err(e) => return reply(StatusCode::INTERNAL_SERVER_ERROR, &e),
            };
            ([(CONTENT_TYPE, "application/json")], json).into_response()
        }
        Ok(InvokeResponse::Ok(InvokeResponseBody::Raw(bytes))) => bytes.into_response(),
        Ok(InvokeResponse::Err(e)) => (
            StatusCode::BAD_REQUEST,
            [(CONTENT_TYPE, "application/json")],
            e.0.to_string(),
        )
            .into_response(),
        Err((status, e)) => reply(status, &e),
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
    who.peer
        .as_ref()
        .map(|p| p.device.login.clone())
        .unwrap_or_default()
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
        let peer = who.peer.clone().unwrap_or_default();
        let caller = Caller {
            login: peer.device.login,
            name: peer.name,
        };
        map.insert(
            "caller".into(),
            serde_json::to_value(caller).map_err(|e| e.to_string())?,
        );
    }
    Ok(())
}
