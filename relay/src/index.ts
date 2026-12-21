// The relay at relay.ai-centurion.io. `/r/<room>/mac` and `/r/<room>/device` are WebSockets into the room's Durable
// Object (room.ts); everything else is the fixed loader (relay/loader), served as static assets. A phone opens
// `/m/<room>/`, which is the loader too: it reads the room from its own address. `/m/<room>/manifest.json` makes
// the page added to a home screen open that room. A copy deployed to the owner's own Cloudflare account answers
// for the owner's room only (owner.ts).

import { manifest } from "./manifest";
import { servesRoom } from "./owner";
import { ROOM_NAME } from "./protocol";

export { RoomObject } from "./room";

interface Env {
  ROOMS: DurableObjectNamespace;
  ASSETS: Fetcher;
  OWNER_ROOM?: string;
}

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    const url = new URL(request.url);
    const socket = url.pathname.match(/^\/r\/([^/]+)\/(mac|device)$/);
    if (socket) {
      if (!ROOM_NAME.test(socket[1]) || !servesRoom(env.OWNER_ROOM, socket[1])) return new Response("No such room.", { status: 404 });
      if (request.headers.get("Upgrade") !== "websocket") return new Response("Expected a WebSocket.", { status: 426 });
      return env.ROOMS.get(env.ROOMS.idFromName(socket[1])).fetch(request);
    }
    const page = url.pathname.match(/^\/m\/([A-Za-z0-9_-]{43})\/(manifest\.json)?$/);
    if (page && !servesRoom(env.OWNER_ROOM, page[1])) return new Response("No such room.", { status: 404 });
    if (page?.[2]) return Response.json(manifest(page[1]), { headers: { "Content-Type": "application/manifest+json" } });
    // Every Mac's page is the same loader.
    if (page) return env.ASSETS.fetch(new Request(new URL("/index.html", url), request));
    return env.ASSETS.fetch(request);
  },
};
