//! HTTP over ureq, with rustls and the ring cryptography.

use std::sync::Arc;
use std::time::Duration;

use ureq::Agent;
use ureq::tls::{TlsConfig, TlsProvider};

use super::{Http, HttpRequest, HttpResponse};

/// The largest photo or file read: LinkedIn takes files up to 20 MB, and photos and videos up to a few times that.
const LARGEST_BODY: u64 = 200 * 1024 * 1024;

pub struct UreqHttp(Agent);

impl UreqHttp {
    pub fn new() -> UreqHttp {
        // ring, as elsewhere in the workspace, rather than aws-lc-rs and its C build. rustls marks it deprecated only
        // because ring lacks post-quantum key exchange.
        #[allow(deprecated)]
        let tls = TlsConfig::builder()
            .provider(TlsProvider::Rustls)
            .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .build();
        let agent = Agent::config_builder()
            .tls_config(tls)
            .http_status_as_error(false)
            .max_redirects(0)
            .max_redirects_will_error(false)
            .timeout_connect(Some(Duration::from_secs(30)))
            .timeout_recv_response(Some(Duration::from_secs(60)))
            .timeout_global(Some(Duration::from_secs(300)))
            .build()
            .new_agent();
        UreqHttp(agent)
    }
}

impl Http for UreqHttp {
    fn send(&self, request: HttpRequest) -> Result<HttpResponse, String> {
        let done = if request.method == "GET" {
            let mut call = self.0.get(&request.url);
            for (name, value) in &request.headers {
                call = call.header(name, value);
            }
            call.call()
        } else {
            let mut call = self.0.post(&request.url);
            for (name, value) in &request.headers {
                call = call.header(name, value);
            }
            call.send(&request.body[..])
        };
        let mut response = done.map_err(|e| format!("Could not reach LinkedIn: {e}"))?;
        let headers = response
            .headers()
            .iter()
            .map(|(name, value)| {
                (
                    name.as_str().to_string(),
                    String::from_utf8_lossy(value.as_bytes()).into_owned(),
                )
            })
            .collect();
        let body = response
            .body_mut()
            .with_config()
            .limit(LARGEST_BODY)
            .read_to_vec()
            .map_err(|e| format!("LinkedIn's answer was cut off: {e}"))?;
        Ok(HttpResponse {
            status: response.status().as_u16(),
            headers,
            body,
        })
    }
}
