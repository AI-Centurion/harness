// Byte helpers, and the replay window, as Window in src-tauri/src/remote/tunnel/noise.rs.

export function concat(...parts) {
  const out = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
  let at = 0;
  for (const p of parts) out.set(p, at), (at += p.length);
  return out;
}

const SIZE = 1024n;

// The nonces seen among the last 1024: refuses one seen before, or older than that.
export class Window {
  top = 0n; // one more than the highest nonce seen
  seen = new Set();

  fresh(n) {
    return n >= this.top || (this.top - 1n - n < SIZE && !this.seen.has(n));
  }

  mark(n) {
    this.seen.add(n);
    if (n < this.top) return;
    this.top = n + 1n;
    for (const old of this.seen) if (this.top - 1n - old >= SIZE) this.seen.delete(old);
  }
}
