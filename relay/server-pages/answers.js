// A server's answer as this address shows it: allowed in the frame, and each page with page.js added first.

const PAGE_SCRIPT = "/__harness/pages/page.js";
// Before anything of the page's own, but after its doctype, without which the browser would lay it out as an old page.
const DOCTYPE = /^(?:\u00ef\u00bb\u00bf)?\s*(?:<!--[\s\S]*?-->\s*)*<!doctype[^>]*>/i;

const latin1 = new TextDecoder("latin1");
const ascii = new TextEncoder();

// `head` is what the service worker gets first; `body(bytes)` gives each part of the body as the page gets it.
export function pageAnswer({ status, headers }, navigates) {
  const of = (name) => headers.find(([n]) => n === name)?.[1] ?? "";
  const isPage = navigates && /^(text\/html|application\/xhtml)/i.test(of("content-type"));
  const policy = of("content-security-policy");
  const dropped = ["x-frame-options", "set-cookie", ...(isPage ? ["content-length"] : [])];
  const kept = headers.filter(([name]) => !dropped.includes(name)).map(([name, value]) => [name, name.startsWith("content-security-policy") ? frameable(value) : value]);
  let first = isPage;
  const body = (bytes) => {
    if (!first || !bytes.length) return bytes;
    first = false;
    return withScript(bytes, policy.match(/'nonce-([\w+/=-]+)'/)?.[1]);
  };
  return { head: { status, headers: kept }, body };
}

// A content security policy without who may frame the page, as only this address's own page does.
const frameable = (policy) => policy.split(";").filter((rule) => !/^\s*frame-ancestors\b/i.test(rule)).join(";");

// Bytes, one character each, so any part of a character stays as it was.
function withScript(bytes, nonce) {
  const at = latin1.decode(bytes.subarray(0, 4096)).match(DOCTYPE)?.[0].length ?? 0;
  const script = ascii.encode(`<script src="${PAGE_SCRIPT}"${nonce ? ` nonce="${nonce}"` : ""}></script>`);
  const out = new Uint8Array(bytes.length + script.length);
  out.set(bytes.subarray(0, at));
  out.set(script, at);
  out.set(bytes.subarray(at), at + script.length);
  return out;
}
