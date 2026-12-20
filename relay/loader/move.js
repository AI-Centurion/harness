// Moves a link (link.js) onto a data channel straight to the Mac once one opens (rtc.js). Each side moves on its own: it
// sends `{"op":"moved"}` on stream 0 through the relay, the last frame it sends there, and sends every later frame on
// the channel. Each side reads the channel only after it reads the other's `moved` from the relay, so frames keep
// their order across the move. The Mac's side is src-tauri/src/remote/session/route.rs.

// The stream of the tunnel's own messages; requests are numbered from 1.
export const CONTROL = 0;
export const MOVED = "moved";
// Whether a relay socket or a data channel takes frames.
export const isOpen = (path) => path.readyState === WebSocket.OPEN || path.readyState === "open";

// The link's methods for the move.
export const moving = {
  // Takes the open data channel `dc`; `close()` lets go of its connection. Moves this page's frames onto it, after
  // everything already sent, and reads its frames once the Mac says it moved too.
  useDirect(dc, close) {
    if (this.closed || this.direct) return close();
    this.direct = { dc, close };
    dc.onmessage = (e) => (this.receiving = this.receiving.then(() => this.directFrame(new Uint8Array(e.data))));
    dc.onclose = () => (this.reading || this.out === dc ? this.end() : this.dropDirect());
    this.sending = this.sending.then(async () => {
      if (this.direct?.dc !== dc || !isOpen(dc)) return;
      await this.sendNow(CONTROL, { header: { op: MOVED } }, false);
      this.out = dc;
    });
  },

  directFrame(frame) {
    if (this.reading) return this.arrived(frame);
    this.held.push(frame);
  },

  async macMoved() {
    if (!this.direct) return this.end();
    this.reading = true;
    for (const frame of this.held.splice(0)) await this.arrived(frame);
  },

  // The channel closed before either side moved onto it: the tunnel stays on the relay.
  dropDirect() {
    this.direct?.close();
    this.direct = null;
    this.held = [];
  },
};
