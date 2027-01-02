//! HTTP over ureq, with rustls and the ring cryptography.

use std::sync::Arc;
use std::time::Duration;

use ureq::tls::{TlsConfig, TlsProvider};
use ureq::{Agent, Body};

use super::http::{Http, HttpRequest, HttpResponse, HttpStream};

/// Files up to 100 MiB, encrypted, fit.
const LARGEST_BODY: u64 = 110 * 1024 * 1024;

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
            .timeout_recv_response(Some(Duration::from_secs(30)))
            .build()
            .new_agent();
        UreqHttp(agent)
    }

    fn call(
        &self,
        request: HttpRequest,
        per_read: Option<Duration>,
        overall: Option<Duration>,
    ) -> Result<ureq::http::Response<Body>, String> {
        let done = if request.method == "GET" {
            let mut call = self.0.get(&request.url);
            for (name, value) in &request.headers {
                call = call.header(name, value);
            }
            call.config()
                .timeout_per_read(per_read)
                .timeout_global(overall)
                .build()
                .call()
        } else {
            let mut call = self.0.post(&request.url);
            for (name, value) in &request.headers {
                call = call.header(name, value);
            }
            call.config()
                .timeout_per_read(per_read)
                .timeout_global(overall)
                .build()
                .send(&request.body[..])
        };
        done.map_err(|e| format!("Could not reach Google: {e}"))
    }
}

fn headers_of(response: &ureq::http::Response<Body>) -> Vec<(String, String)> {
    response
        .headers()
        .iter()
        .map(|(name, value)| {
            (
                name.as_str().to_string(),
                String::from_utf8_lossy(value.as_bytes()).into_owned(),
            )
        })
        .collect()
}

impl Http for UreqHttp {
    fn send(&self, request: HttpRequest) -> Result<HttpResponse, String> {
        let mut response = self.call(request, None, Some(Duration::from_secs(600)))?;
        let headers = headers_of(&response);
        let body = response
            .body_mut()
            .with_config()
            .limit(LARGEST_BODY)
            .read_to_vec()
            .map_err(|e| format!("Google's answer was cut off: {e}"))?;
        Ok(HttpResponse {
            status: response.status().as_u16(),
            headers,
            body,
        })
    }

    fn open(&self, request: HttpRequest) -> Result<HttpStream, String> {
        let response = self.call(
            request,
            Some(Duration::from_secs(60)),
            Some(Duration::from_secs(30 * 60)),
        )?;
        let status = response.status().as_u16();
        Ok(HttpStream {
            status,
            body: Box::new(response.into_body().into_reader()),
        })
    }
}
