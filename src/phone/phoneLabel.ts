// What this phone is, for the Mac's list of phones getting notifications: "iPhone (Safari)".
export function phoneLabel() {
  const ua = navigator.userAgent;
  const device = /iPhone/.test(ua) ? "iPhone" : /Android/.test(ua) ? "Android" : /iPad/.test(ua) || navigator.maxTouchPoints > 1 ? "iPad" : "Phone";
  const browser = /CriOS|Chrome/.test(ua) ? "Chrome" : /FxiOS|Firefox/.test(ua) ? "Firefox" : /Safari/.test(ua) ? "Safari" : "browser";
  return `${device} (${browser})`;
}
