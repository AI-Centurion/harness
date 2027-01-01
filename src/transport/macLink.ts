// The Noise tunnel to the Mac that the loader on the relay opened before it started the app (relay/loader/loader.js
// and link.js). Each request is a JSON header and a body of bytes, answered the same way; a stream stays open for a
// terminal.

export type Message = { header: Record<string, unknown>; body: Uint8Array };
export type Stream = { send(header: object, body?: Uint8Array): void; end(): void };

export interface Link {
  closed: boolean;
  request(header: object, body?: Uint8Array): Promise<Message>;
  stream(header: object, body: Uint8Array | undefined, onMessage: (header: Record<string, unknown>, body: Uint8Array) => void, onEnd: () => void): Stream;
}

// What the loader leaves on `window.__harness`: the open link, and how to open another once it closes. `connect`
// closes its socket when `signal` aborts, and fails with `asking` set when the Mac does not let this browser in any more.
export type Harness = { link: Link; access: string; room: string; connect(signal: AbortSignal): Promise<Link> };

const harness = () => (window as unknown as { __harness: Harness }).__harness;

export const link = () => harness().link;

// How long one try to open a link may take. Longer than a connection check waits, so on a slow network the checks that
// follow wait for the same try instead of each starting over.
const OPEN_WITHIN = 10_000;

// The try to open a new link, until it fails or `openLink` has given its link.
let opening: { link: Promise<Link>; stop(): void } | null = null;

function startOpening(h: Harness) {
  const stopped = new AbortController();
  const stop = () => {
    if (opening === attempt) opening = null;
    stopped.abort();
  };
  const timer = setTimeout(stop, OPEN_WITHIN);
  const link = abortable(h.connect(stopped.signal), stopped.signal).then((opened) => {
    // From here on stopping would close the link in use.
    attempt.stop = () => {};
    return (h.link = opened);
  });
  const attempt = { link, stop };
  link
    .catch(() => {
      if (opening === attempt) opening = null;
    })
    .finally(() => clearTimeout(timer));
  return attempt;
}

// Gives up the try to open a link, if one is under way: the next `openLink` starts another.
export const stopOpening = () => opening?.stop();

// The open link: the same one, or a new one when it had closed. `replaced` says a new one was opened, so
// terminals on the old one are gone. Fails once `limit` aborts; the try goes on for the next call.
export async function openLink(limit: AbortSignal): Promise<{ link: Link; replaced: boolean }> {
  const h = harness();
  if (!opening && !h.link.closed) return { link: h.link, replaced: false };
  const attempt = (opening ??= startOpening(h));
  const link = await abortable(attempt.link, limit);
  if (opening === attempt) opening = null;
  return { link, replaced: true };
}

// `promise`, or a rejection with an AbortError once `signal` aborts.
export function abortable<T>(promise: Promise<T>, signal: AbortSignal): Promise<T> {
  const aborted = () => new DOMException("The operation was aborted.", "AbortError");
  if (signal.aborted) return Promise.reject(aborted());
  return new Promise((resolve, reject) => {
    signal.addEventListener("abort", () => reject(aborted()));
    promise.then(resolve, reject);
  });
}

// A command's answer as a `Response`, as `fetch` gave it when the phone reached the Mac over HTTP.
export function asResponse({ header, body }: Message) {
  return new Response(body as Uint8Array<ArrayBuffer>, { status: (header.status as number) ?? 502 });
}
