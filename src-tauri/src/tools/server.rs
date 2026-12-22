//! The HTTP server, and the check every request passes first.

use super::*;

#[derive(Clone)]
pub(super) struct Server {
    pub(super) app: AppHandle,
    pub(super) hosts: [String; 2],
    pub(super) token: String,
    /// The tokens `/chat` takes, and the only ones it takes.
    pub(super) chats: ChatTokens,
}

/// The chat whose Claude is calling `/chat`, from its token.
#[derive(Clone, Copy)]
pub(super) struct ChatId(pub(super) i64);

pub(super) async fn serve(server: Server, listener: std::net::TcpListener) {
    let Ok(listener) = tokio::net::TcpListener::from_std(listener) else {
        return;
    };
    let router = Router::new()
        .route("/mcp", post(mcp))
        .route("/chat", post(chat_mcp))
        .layer(middleware::from_fn_with_state(server.clone(), guard))
        .with_state(server);
    let _ = axum::serve(listener, router).await;
}

pub(super) async fn guard(State(s): State<Server>, mut req: Request, next: Next) -> Response {
    let headers = req.headers();
    let host = headers.get(HOST).and_then(|v| v.to_str().ok());
    if !host.is_some_and(|h| s.hosts.iter().any(|a| a == h)) || headers.contains_key(ORIGIN) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let sent = headers
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .unwrap_or_default();
    if req.uri().path() != "/chat" {
        if !same(sent.as_bytes(), s.token.as_bytes()) {
            return StatusCode::UNAUTHORIZED.into_response();
        }
        return next.run(req).await;
    }
    let Some(chat) = chat_for(&s.chats.lock().unwrap_or_else(|e| e.into_inner()), sent) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    req.extensions_mut().insert(ChatId(chat));
    next.run(req).await
}

/// Constant time for equal lengths; the length is not secret.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}

/// The chat `sent` is the token of, compared in constant time with each.
pub(super) fn chat_for(chats: &HashMap<String, i64>, sent: &str) -> Option<i64> {
    chats
        .iter()
        .filter(|(token, _)| !sent.is_empty() && same(sent.as_bytes(), token.as_bytes()))
        .map(|(_, c)| *c)
        .next()
}

/// Which tools a route serves: the owner's, or those of one chat's Claude.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Scope {
    Owner,
    Chat(i64),
}
