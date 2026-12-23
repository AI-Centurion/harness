// One Durable Object per Mac, holding its sockets with the hibernation API: the room sleeps between frames, and the
// role of each socket is kept on the socket itself (serializeAttachment), so it survives the sleep.

import { DurableObject } from "cloudflare:workers";
import { Room, type Peer, type Role } from "./protocol";

function peer(ws: WebSocket): Peer {
  return {
    send: (data) => ws.send(data),
    close: (code, reason) => ws.close(code, reason),
    role: () => ws.deserializeAttachment() as Role | null,
    setRole: (role) => ws.serializeAttachment(role),
  };
}

export class RoomObject extends DurableObject {
  private room: Room | undefined;

  private logic(name: string) {
    this.room ??= new Room(name, {
      peers: () => this.ctx.getWebSockets().map(peer),
      random: (n) => crypto.getRandomValues(new Uint8Array(n)),
      now: () => Date.now(),
      storage: this.ctx.storage,
    });
    return this.room;
  }

  async fetch(request: Request): Promise<Response> {
    const url = new URL(request.url);
    const [, , name, side] = url.pathname.split("/");
    const { 0: client, 1: server } = new WebSocketPair();
    // The room's name goes with every socket, as the object is rebuilt without it after hibernating.
    this.ctx.acceptWebSocket(server, [name]);
    // Answered without waking the room: the Mac and the page send "ping" to keep their sockets open.
    this.ctx.setWebSocketAutoResponse(new WebSocketRequestResponsePair("ping", "pong"));
    if (side === "mac") this.logic(name).macArrived(peer(server));
    else this.logic(name).deviceArrived(peer(server), side === "runner");
    return new Response(null, { status: 101, webSocket: client });
  }

  async webSocketMessage(ws: WebSocket, message: string | ArrayBuffer) {
    const name = this.ctx.getTags(ws)[0];
    await this.logic(name).message(peer(ws), typeof message === "string" ? message : new Uint8Array(message));
  }

  async webSocketClose(ws: WebSocket) {
    this.logic(this.ctx.getTags(ws)[0]).closed(peer(ws));
  }

  async webSocketError(ws: WebSocket) {
    this.logic(this.ctx.getTags(ws)[0]).closed(peer(ws));
  }
}
