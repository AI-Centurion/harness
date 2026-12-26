//! One request to a server and its answer, both streamed, and the bytes both ways once it became a WebSocket.

use axum::body::Body;
use axum::extract::Request;
use axum::http::{StatusCode, Uri, Version};
use axum::response::Response;
use hyper_util::rt::TokioIo;

use super::*;

/// Passes `request`, from the page at origin `page`, to the server at `address`, on a `connection` made for it.
pub(super) async fn exchange(connection: Box<dyn Connection>, address: &Address, page: &str, mut request: Request) -> Result<Response, String> {
    let (mut sender, serving) = hyper::client::conn::http1::Builder::new().handshake(TokioIo::new(connection)).await.map_err(|e| e.to_string())?;
    tokio::spawn(serving.with_upgrades());
    let page_side = hyper::upgrade::on(&mut request);
    let path = request.uri().path_and_query().map_or("/", |p| p.as_str()).to_string();
    *request.uri_mut() = path.parse::<Uri>().map_err(|e| e.to_string())?;
    *request.version_mut() = Version::HTTP_11;
    to_server(request.headers_mut(), address, page);
    let mut answer = sender.send_request(request).await.map_err(|e| e.to_string())?;
    if answer.status() == StatusCode::SWITCHING_PROTOCOLS {
        let server_side = hyper::upgrade::on(&mut answer);
        tokio::spawn(async move {
            if let (Ok(page), Ok(server)) = tokio::join!(page_side, server_side) {
                let _ = tokio::io::copy_bidirectional(&mut TokioIo::new(page), &mut TokioIo::new(server)).await;
            }
        });
    }
    to_page(answer.headers_mut(), address, page);
    Ok(answer.map(Body::new))
}
