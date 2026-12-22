//! Attaching images, and running a command through the window's own handler.

use super::*;

/// `save_attachment` for a tunnel, as its access label allows: the message is the image's bytes, at most
/// `attachments::MAX` and a little (tunnel/frames.rs `MAX_MESSAGE`), so `attachments::save` refuses one too large.
pub(super) async fn attach(app: &AppHandle, who: &Who, body: Vec<u8>) -> Msg {
    if let Verdict::Refuse(e) = access::verdict("save_attachment", who.access) {
        return failed(StatusCode::FORBIDDEN, &e);
    }
    let app = app.clone();
    match tauri::async_runtime::spawn_blocking(move || crate::attachments::save(&app, &body)).await
    {
        Ok(Ok(path)) => answered(
            StatusCode::OK,
            serde_json::json!({}),
            serde_json::Value::from(path).to_string(),
        ),
        Ok(Err(e)) => failed(StatusCode::BAD_REQUEST, &e),
        Err(e) => failed(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

/// Runs a command through the main window's own invoke handler, so arguments, state and errors are handled exactly
/// as for the window. The request names the window's own address, so Tauri treats it as the window's call. Callers
/// decide which commands may be run: the phone's `call` and the Harness tools (tools.rs).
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
