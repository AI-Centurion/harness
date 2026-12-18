//! The built UI's pages, and the pairing page.

use super::*;

/// The built UI, embedded in the app at build time, as the window loads it.
pub(super) async fn page(State(s): State<Server>, uri: Uri) -> Response {
    if let Some(asset) = s.app.asset_resolver().get(uri.path().to_string()) {
        return ([(CONTENT_TYPE, asset.mime_type)], asset.bytes).into_response();
    }
    #[cfg(debug_assertions)]
    if let Some((bytes, mime)) = dev_file(uri.path()) {
        return ([(CONTENT_TYPE, mime)], bytes).into_response();
    }
    reply(
        StatusCode::NOT_FOUND,
        "No such page. In a development build, run `npm run build` so there is a page to serve.",
    )
}

/// A development build embeds no UI (the window loads it from the Vite dev server), so it serves what
/// `npm run build` last wrote to the repository's dist/ folder. Never compiled into a release build.
#[cfg(debug_assertions)]
pub(super) fn dev_file(path: &str) -> Option<(Vec<u8>, String)> {
    let root = std::fs::canonicalize(concat!(env!("CARGO_MANIFEST_DIR"), "/../dist")).ok()?;
    let relative = match path.trim_start_matches('/') {
        "" => "index.html",
        p => p,
    };
    // The path comes from the network: canonicalize resolves `..` and symlinks, so anything outside dist/ fails here.
    let file = std::fs::canonicalize(root.join(relative))
        .ok()
        .filter(|f| f.starts_with(&root) && f.is_file())?;
    let bytes = std::fs::read(&file).ok()?;
    let mime = tauri::utils::mime_type::MimeType::parse(&bytes, &file.to_string_lossy());
    Some((bytes, mime))
}

pub(super) const ASKING_NOTE: &str = "<p class=error>Harness on the Mac is asking whether this device may read. Once it is \
     allowed there, reload this page. To use Harness fully from here, pair with the token instead.</p>";

pub(super) const NOT_INVITED_NOTE: &str =
    "<p class=error>You have not been invited to read this Harness. Ask its owner to invite you, then reload this page.</p>";

pub(super) const REFUSED_NOTE: &str =
    "<p class=error>The token this phone had was refused. A new token may have been made on the Mac.</p>";

/// The one page served without the token: it asks for it.
pub(super) const PAIR_PAGE: &str = r##"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="color-scheme" content="dark">
<meta name="theme-color" content="#1c1c1e">
<link rel="manifest" href="/manifest.json">
<title>Pair with Harness</title>
<style>
body { font: 16px system-ui, sans-serif; background: #1e1e1e; color: #ddd; margin: 2rem 1.25rem; max-width: 30rem; }
input, button { font: inherit; padding: .6rem; border-radius: 6px; border: 1px solid #555; }
input { width: 100%; box-sizing: border-box; background: #111; color: inherit; margin: .5rem 0 1rem; }
button { background: #2d5fa0; color: white; border: 0; }
.error { color: #f88; }
</style>
</head>
<body>
<h1>Pair with Harness</h1>
{note}
<form>
<label for=token>Pairing token, from Pair phone in Harness on the Mac</label>
<input id=token autocomplete=off autocapitalize=off spellcheck=false required>
<button>Pair</button>
</form>
<p id=message class=error role=alert></p>
<script>
pub(super) const message = document.getElementById("message");
async function pair(token) {
  message.textContent = "";
  try {
    const res = await fetch("/pair", { method: "POST", body: token });
    if (res.ok) {
      // A new pairing (not the empty cookie check) shows the welcome steps again; the key is read by PhoneWelcome in src/App.tsx.
      if (token) localStorage.removeItem("phoneWelcomeDone");
      return location.reload();
    }
    if (!token) return;
    message.textContent = res.status === 401
      ? "The Mac refused this token. Check it against Pair phone in Harness on the Mac."
      : "The Mac answered: " + (await res.json());
  } catch {
    message.textContent = "Cannot reach the Mac. Check that Tailscale is on, on this phone and on the Mac, and that Harness is open there with phone access switched on.";
  }
}
document.querySelector("form").onsubmit = (e) => {
  e.preventDefault();
  pair(document.getElementById("token").value);
};
// The QR code in the Pair phone dialog opens this address with the token after the # sign. Take it out of the address
// at once, so it is not left in the address bar, history or a bookmark, and send it as if typed. Only sent, never put
// in the page.
pub(super) const fromLink = location.hash.slice(1);
if (fromLink) {
  history.replaceState(null, "", location.pathname + location.search);
  pair(fromLink);
} else {
  // An empty token asks the Mac to check the cookie this phone may already hold; see `pair` in remote.rs.
  pair("");
}
</script>
</body>
</html>
"##;
