// What the page's address says: the room (the Mac's public key) in `/m/<room>/`, and a pairing, invite or build link's
// `#pair=<code>.<Mac's Noise key>`, `#invite=<code>.<key>` or `#key=<code>.<key>`. A build link opens a development
// copy of Harness built in a cloud environment, and works for every browser that opens it.

export function room(pathname) {
  return pathname.match(/^\/m\/([A-Za-z0-9_-]{43})\/$/)?.[1] ?? null;
}

// `{ kind: "pair" | "invite" | "key", code, mac }` with the Mac's key as bytes, or null.
export function link(hash) {
  const m = hash.match(/^#(pair|invite|key)=([A-Za-z0-9_-]+)\.([A-Za-z0-9_-]{43})$/);
  return m ? { kind: m[1], code: m[2], mac: fromB64url(m[3]) } : null;
}

// What a link pasted into this page leads to: `{ link }` for a pairing or invite link to this page's room `here`, `{ go }`
// with the address to open for one to another Mac's room on this relay, or null for anything else.
export function pasted(text, here, origin) {
  let url;
  try {
    url = new URL(text.trim());
  } catch {
    return null;
  }
  const to = url.origin === origin ? room(url.pathname) : null;
  const found = link(url.hash);
  if (!to || !found) return null;
  return to === here ? { link: found } : { go: url.href };
}

export function fromB64url(text) {
  const bin = atob(text.replace(/-/g, "+").replace(/_/g, "/"));
  return Uint8Array.from(bin, (c) => c.charCodeAt(0));
}

// A name for this device the owner recognizes in Harness's device list.
export function deviceName(userAgent) {
  if (/iPhone/.test(userAgent)) return "iPhone";
  if (/iPad/.test(userAgent)) return "iPad";
  if (/Android/.test(userAgent)) return "Android phone";
  if (/Macintosh/.test(userAgent)) return "Mac browser";
  return "Browser";
}
