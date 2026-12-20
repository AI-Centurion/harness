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
// fails with `asking` set when the Mac does not let this browser in any more.
export type Harness = { link: Link; access: string; room: string; connect(): Promise<Link> };

const harness = () => (window as unknown as { __harness: Harness }).__harness;

export const link = () => harness().link;

// The open link: the same one, or a new one when it had closed. `replaced` says a new one was opened, so
// terminals on the old one are gone.
export async function openLink(): Promise<{ link: Link; replaced: boolean }> {
  const h = harness();
  if (!h.link.closed) return { link: h.link, replaced: false };
  h.link = await h.connect();
  return { link: h.link, replaced: true };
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
