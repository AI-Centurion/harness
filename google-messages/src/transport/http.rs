//! HTTP as the rest of the helper needs it. The helper uses `UreqHttp`; tests give a stand-in for Google's servers.

use std::io::Read;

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

/// A response whose body is read as it arrives: the live connection.
pub struct HttpStream {
    pub status: u16,
    /// Fails when nothing arrives for a minute.
    pub body: Box<dyn Read + Send>,
}

pub trait Http: Send + Sync {
    /// Sends `request` and reads the whole response. Gives up when its headers do not arrive within 30 seconds.
    /// Redirects are not followed.
    fn send(&self, request: HttpRequest) -> Result<HttpResponse, String>;

    /// Sends `request` and gives its response as it arrives, for up to 30 minutes.
    fn open(&self, request: HttpRequest) -> Result<HttpStream, String>;
}

impl HttpResponse {
    /// The values of the header `name`, in any case.
    pub fn header_values<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        header_values(&self.headers, name)
    }

    pub fn header<'a>(&'a self, name: &'a str) -> Option<&'a str> {
        self.header_values(name).next()
    }
}

pub fn header_values<'a>(
    headers: &'a [(String, String)],
    name: &'a str,
) -> impl Iterator<Item = &'a str> + 'a {
    headers
        .iter()
        .filter(move |(n, _)| n.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.as_str())
}
