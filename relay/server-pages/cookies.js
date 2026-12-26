// The open server's cookies. A browser lets no script set or read a request's cookies, so this page keeps them itself:
// from each answer's Set-Cookie and page.js's `document.cookie`, and into each request.

export class CookieJar {
  // `all` is what was saved; `save()` is called after each change.
  constructor(all, save = () => {}, now = Date.now) {
    Object.assign(this, { all: all ?? [], save, now });
  }

  // Takes the cookies an answer sets. `path` is the request's.
  received(headers, path) {
    const set = headers.filter(([name]) => name === "set-cookie");
    for (const [, text] of set) this.put(parse(text, path, this.now()));
    if (set.length) this.save();
  }

  // Takes `document.cookie = text` of a page at `path`, which may neither make nor change a cookie kept from scripts.
  setByPage(text, path) {
    const cookie = parse(text, path, this.now());
    if (!cookie || cookie.httpOnly || this.all.some((c) => c.httpOnly && same(c, cookie))) return;
    this.put(cookie);
    this.save();
  }

  put(cookie) {
    if (!cookie) return;
    this.all = this.all.filter((c) => !same(c, cookie));
    if (!this.expired(cookie)) this.all.push(cookie);
  }

  expired = (cookie) => cookie.expires !== null && cookie.expires <= this.now();

  header = (path) => this.text(path, () => true);
  // `document.cookie`.
  visible = (path) => this.text(path, (c) => !c.httpOnly);

  text(path, keep) {
    const at = path.split(/[?#]/)[0];
    const sent = this.all.filter((c) => !this.expired(c) && matches(at, c.path) && keep(c));
    // The most specific path first, as browsers send them.
    return sent.sort((a, b) => b.path.length - a.path.length).map((c) => (c.name ? `${c.name}=${c.value}` : c.value)).join("; ");
  }
}

const same = (a, b) => a.name === b.name && a.path === b.path;
const matches = (path, cookie) => path === cookie || path.startsWith(cookie.endsWith("/") ? cookie : `${cookie}/`);
const folder = (path) => path.split(/[?#]/)[0].replace(/\/[^/]*$/, "") || "/";

function parse(text, path, now) {
  const [first, ...rest] = text.split(";").map((part) => part.trim());
  const cut = first.indexOf("=");
  const [name, value] = cut < 0 ? ["", first] : [first.slice(0, cut).trim(), first.slice(cut + 1).trim()];
  if (!name && !value) return null;
  const attribute = new Map(rest.map((part) => [part.split("=")[0].trim().toLowerCase(), part.slice(part.indexOf("=") + 1).trim()]));
  const at = attribute.get("path");
  return { name, value, path: at?.startsWith("/") ? at : folder(path), expires: expiry(attribute, now), httpOnly: attribute.has("httponly") };
}

// When a cookie runs out, in milliseconds since 1970, or null for one with no end.
function expiry(attribute, now) {
  const seconds = Number.parseInt(attribute.get("max-age"), 10);
  if (!Number.isNaN(seconds)) return now + seconds * 1000;
  const date = Date.parse(attribute.get("expires"));
  return Number.isNaN(date) ? null : date;
}
