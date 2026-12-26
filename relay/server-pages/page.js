// Added to each of a server's pages before its own scripts (answers.js). A service worker sees neither WebSockets nor
// cookies, so this gives the page both through the page around it (open.js), which has the tunnel to the Mac.
(() => {
  let around = window;
  while (!around.harnessServer && around !== around.parent) around = around.parent;
  const server = around.harnessServer;
  if (!server) return;

  Object.defineProperty(Document.prototype, "cookie", {
    configurable: true,
    get: () => server.cookies.visible(location.pathname),
    set: (text) => server.cookies.setByPage(String(text), location.pathname),
  });
  // It would show and change the browser's own cookies, which the server never gets.
  Object.defineProperty(window, "cookieStore", { configurable: true, value: undefined });
  // One would take the place of the service worker that brings the server's pages.
  if (window.ServiceWorkerContainer) ServiceWorkerContainer.prototype.register = () => Promise.reject(new DOMException("A server opened on a phone has no service worker.", "NotSupportedError"));

  const BrowserWebSocket = window.WebSocket;
  const [CONNECTING, OPEN, CLOSING, CLOSED] = [0, 1, 2, 3];
  const EVENTS = ["open", "message", "error", "close"];

  class ServerWebSocket extends EventTarget {
    readyState = CONNECTING;
    binaryType = "blob";
    bufferedAmount = 0;
    extensions = "";
    protocol = "";

    constructor(address, protocols = []) {
      const url = new URL(address, location.href);
      // The server's own address too, for a page that has it written in.
      if (url.host !== location.host && url.host !== server.host) return new BrowserWebSocket(address, protocols);
      super();
      this.url = url.href.replace(/^http/, "ws");
      for (const type of EVENTS) this[`on${type}`] = null;
      this.socket = server.openSocket(url.pathname + url.search, [protocols].flat(), {
        open: (protocol) => {
          this.protocol = protocol;
          this.readyState = OPEN;
          this.tell(new Event("open"));
        },
        message: (data) => this.tell(new MessageEvent("message", { data: this.received(data), origin: url.origin })),
        close: (code, reason, wasClean) => {
          this.readyState = CLOSED;
          if (!wasClean) this.tell(new Event("error"));
          this.tell(new CloseEvent("close", { code, reason, wasClean }));
        },
      });
      // What is sent waits for a Blob sent before it to be read.
      this.sending = Promise.resolve();
    }

    tell(event) {
      this[`on${event.type}`]?.call(this, event);
      this.dispatchEvent(event);
    }

    // Bytes copied into this window's own types, which the page may test for.
    received(data) {
      if (typeof data === "string") return data;
      const { buffer } = new Uint8Array(data);
      return this.binaryType === "arraybuffer" ? buffer : new Blob([buffer]);
    }

    send(data) {
      if (this.readyState === CONNECTING) throw new DOMException("The WebSocket is still connecting.", "InvalidStateError");
      if (this.readyState !== OPEN) return;
      this.sending = this.sending.then(async () => this.socket.send(await sendable(data)));
    }

    close(code, reason) {
      if (this.readyState >= CLOSING) return;
      this.readyState = CLOSING;
      this.sending.then(() => this.socket.close(code, reason));
    }
  }
  Object.assign(ServerWebSocket, { CONNECTING, OPEN, CLOSING, CLOSED });
  Object.assign(ServerWebSocket.prototype, { CONNECTING, OPEN, CLOSING, CLOSED });
  window.WebSocket = ServerWebSocket;

  async function sendable(data) {
    if (data instanceof Blob) return new Uint8Array(await data.arrayBuffer());
    if (data instanceof ArrayBuffer) return new Uint8Array(data.slice(0));
    if (ArrayBuffer.isView(data)) return new Uint8Array(data.buffer, data.byteOffset, data.byteLength).slice();
    return String(data);
  }
})();
