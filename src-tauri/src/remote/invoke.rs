//! Attaching images, and running a command through the window's own handler.

use super::*;

/// `save_attachment` for the phone and for guests, as its access label allows: the body is the image's bytes, read
/// only up to `attachments::MAX`, so an oversized upload is cut off at that size and never held whole in memory or
/// written to disk.
pub(super) async fn attach(
    State(s): State<Server>,
    Extension(who): Extension<Who>,
    body: Result<Bytes, BytesRejection>,
) -> Response {
    if let Verdict::Refuse(e) = access::verdict("save_attachment", who.access) {
        return reply(StatusCode::FORBIDDEN, &e);
    }
    let body = match body {
        Ok(b) => b,
        Err(e) if e.status() == StatusCode::PAYLOAD_TOO_LARGE => {
            return reply(e.status(), crate::attachments::TOO_LARGE)
        }
        Err(e) => return reply(e.status(), &e.body_text()),
    };
    match tauri::async_runtime::spawn_blocking(move || crate::attachments::save(&s.app, &body))
        .await
    {
        Ok(Ok(path)) => reply(StatusCode::OK, &path),
        Ok(Err(e)) => reply(StatusCode::BAD_REQUEST, &e),
        Err(e) => reply(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

/// Runs a command through the main window's own invoke handler, so arguments, state and errors are handled exactly
/// as for the window. The request names the window's own address, so Tauri treats it as the window's call. Callers
/// decide which commands may be run: the phone's `call` and the assistant's tools (tools.rs).
pub(crate) async fn invoke(
    app: &AppHandle,
    cmd: String,
    args: serde_json::Value,
) -> Result<InvokeResponse, (StatusCode, String)> {
    let Some(webview) = app.get_webview_window("main") else {
        return Err((
            StatusCode::SERVICE_UNAVAILABLE,
            "The app's window is closed.".into(),
        ));
    };
    let invoke_key = app.invoke_key().to_string();
    let (tx, rx) = tokio::sync::oneshot::channel();
    // Blocking: `url` waits on the main thread, and commands that are not async run on the calling thread.
    let started = tauri::async_runtime::spawn_blocking(move || {
        let url = webview.url().map_err(|e| e.to_string())?;
        let request = InvokeRequest {
            cmd,
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url,
            body: InvokeBody::Json(args),
            headers: Default::default(),
            invoke_key,
        };
        webview.on_message(
            request,
            Box::new(move |_, _, response, _, _| drop(tx.send(response))),
        );
        Ok::<(), String>(())
    })
    .await;
    if let Err(e) = started.map_err(|e| e.to_string()).and_then(|r| r) {
        return Err((StatusCode::INTERNAL_SERVER_ERROR, e));
    }
    rx.await.map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            "The command gave no answer.".into(),
        )
    })
}
