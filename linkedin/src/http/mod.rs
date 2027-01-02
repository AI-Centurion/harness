//! HTTP as the rest of the helper needs it. The helper uses `UreqHttp`; tests run it against a stand-in server.

pub mod ureq_http;

#[derive(Clone, Debug)]
pub struct HttpRequest {
    /// GET or POST.
    pub method: &'static str,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

#[derive(Clone, Debug, Default)]
pub struct HttpResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

pub trait Http: Send + Sync {
    /// Sends `request` and reads the whole response. Redirects are not followed, as LinkedIn says with one that the
    /// session ended.
    fn send(&self, request: HttpRequest) -> Result<HttpResponse, String>;
}

impl HttpResponse {
    /// The values of the header `name`, in any case.
    pub fn header_values<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.headers
            .iter()
            .filter(move |(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    pub fn header<'a>(&'a self, name: &'a str) -> Option<&'a str> {
        self.header_values(name).next()
    }
}
