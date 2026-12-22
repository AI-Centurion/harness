//! The JSON-RPC answers: the tool list and the result of a call.

use super::*;

pub(super) async fn mcp(State(s): State<Server>, body: Bytes) -> Response {
    rpc(&s, Scope::Owner, &body).await
}

pub(super) async fn chat_mcp(
    State(s): State<Server>,
    Extension(ChatId(chat)): Extension<ChatId>,
    body: Bytes,
) -> Response {
    rpc(&s, Scope::Chat(chat), &body).await
}

/// One JSON-RPC message. Notifications get 202 and no body; no event stream is offered.
pub(super) async fn rpc(s: &Server, scope: Scope, body: &[u8]) -> Response {
    let Ok(msg) = serde_json::from_slice::<Value>(body) else {
        return answer(Value::Null, Err((-32700, "Not JSON.".into())));
    };
    let Some(id) = msg.get("id").cloned() else {
        return StatusCode::ACCEPTED.into_response();
    };
    let params = &msg["params"];
    let (name, tools) = served(scope);
    let result = match msg["method"].as_str().unwrap_or_default() {
        "initialize" => Ok(json!({
            "protocolVersion": params["protocolVersion"].as_str().unwrap_or("2025-06-18"),
            "capabilities": { "tools": {} },
            "serverInfo": { "name": name, "version": s.app.package_info().version.to_string() },
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools.iter().map(schema).collect::<Vec<_>>() })),
        "tools/call" => {
            let tool = params["name"].as_str().unwrap_or_default();
            let ran = match scope {
                Scope::Owner => run(&s.app, tool, &params["arguments"]).await,
                Scope::Chat(chat) => chat::run(&s.app, chat, tool, &params["arguments"]).await,
            };
            let (text, error) = match ran {
                Ok(t) => (t, false),
                Err(e) => (e, true),
            };
            Ok(json!({ "content": [{ "type": "text", "text": text }], "isError": error }))
        }
        m => Err((-32601, format!("Unknown method {m}."))),
    };
    answer(id, result)
}

/// The server name and tools a route serves.
pub(super) fn served(scope: Scope) -> (&'static str, &'static [Tool]) {
    match scope {
        Scope::Owner => (SERVER, TOOLS),
        Scope::Chat(_) => (CHAT_SERVER, chat::TOOLS),
    }
}

pub(super) fn answer(id: Value, result: Result<Value, (i64, String)>) -> Response {
    let body = match result {
        Ok(r) => json!({ "jsonrpc": "2.0", "id": id, "result": r }),
        Err((code, message)) => {
            json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
        }
    };
    ([(CONTENT_TYPE, "application/json")], body.to_string()).into_response()
}

pub(super) fn schema(t: &Tool) -> Value {
    let properties: serde_json::Map<String, Value> = t
        .args
        .iter()
        .map(|(n, ty, d)| (n.to_string(), arg_schema(n, ty, d)))
        .collect();
    let required: Vec<&str> = t
        .args
        .iter()
        .map(|a| a.0)
        .filter(|n| !optional(n))
        .collect();
    json!({ "name": t.name, "description": t.description, "inputSchema": { "type": "object", "properties": properties, "required": required } })
}

/// One argument's schema: its type (an array holds strings) and description, and the values it may take when `choices` names them.
fn arg_schema(name: &str, ty: &str, description: &str) -> Value {
    let mut s = json!({ "type": ty, "description": description });
    if ty == "array" {
        s["items"] = json!({ "type": "string" });
    }
    if let Some(values) = choices(name) {
        s["enum"] = json!(values);
    }
    s
}
