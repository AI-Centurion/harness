//! The names the read-only banner and the chat show for the owner and this Mac.

/// The full name of the person logged in to this Mac, else their user name.
pub fn owner_name() -> String {
    // SAFETY: getpwuid returns a pointer into static storage or null; the strings are read at once.
    unsafe {
        let pw = libc::getpwuid(libc::getuid());
        if pw.is_null() {
            return String::new();
        }
        let text = |p: *const libc::c_char| {
            if p.is_null() {
                String::new()
            } else {
                std::ffi::CStr::from_ptr(p).to_string_lossy().into_owned()
            }
        };
        let full = text((*pw).pw_gecos);
        let full = full.split(',').next().unwrap_or_default().trim();
        if full.is_empty() {
            text((*pw).pw_name)
        } else {
            full.to_string()
        }
    }
}

/// This Mac's name, without `.local`.
pub fn mac_name() -> String {
    let mut buf = [0u8; 256];
    // SAFETY: the buffer is valid for its length, and gethostname writes a NUL-terminated name into it.
    let ok = unsafe { libc::gethostname(buf.as_mut_ptr().cast(), buf.len()) } == 0;
    if !ok {
        return String::new();
    }
    let end = buf.iter().position(|b| *b == 0).unwrap_or(buf.len());
    let name = String::from_utf8_lossy(&buf[..end]);
    name.trim_end_matches(".local").to_string()
}
