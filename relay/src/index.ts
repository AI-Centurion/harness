// The relay on the owner's Cloudflare account, for the owner's room only (owner.ts). `/r/<room>/mac`, `/r/<room>/device` and `/r/<room>/runner` are WebSockets into the room's Durable
// Object (room.ts); everything else is the fixed loader (relay/loader), served as static assets. A phone opens
// `/m/<room>/`, which is the loader too: it reads the room from its own address. `/m/<room>/manifest.json` makes
// the page added to a home screen open that room.

import { manifest } from "./manifest";
import { servesRoom } from "./owner";
import { ROOM_NAME } from "./protocol";

export { RoomObject } from "./room";

interface Env {
  ROOMS: DurableObjectNamespace;
  ASSETS: Fetcher;
  OWNER_ROOM?: string;
}

// No other page may show this one in a frame and have the phone's owner tap in it.
function unframed(page: Response): Response {
  const answer = new Response(page.body, page);
  answer.headers.set("Content-Security-Policy", "frame-ancestors 'none'");
  return answer;
}

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    const url = new URL(request.url);
    const socket = url.pathname.match(/^\/r\/([^/]+)\/(mac|device|runner)$/);
    if (socket) {
      if (!ROOM_NAME.test(socket[1]) || !servesRoom(env.OWNER_ROOM, socket[1])) return new Response("No such room.", { status: 404 });
      if (request.headers.get("Upgrade") !== "websocket") return new Response("Expected a WebSocket.", { status: 426 });
      return env.ROOMS.get(env.ROOMS.idFromName(socket[1])).fetch(request);
    }
    const page = url.pathname.match(/^\/m\/([A-Za-z0-9_-]{43})\/(manifest\.json)?$/);
    if (page && !servesRoom(env.OWNER_ROOM, page[1])) return new Response("No such room.", { status: 404 });
    if (page?.[2]) return Response.json(manifest(page[1]), { headers: { "Content-Type": "application/manifest+json" } });
    // Every Mac's page is the same loader.
    if (page) return unframed(await env.ASSETS.fetch(new Request(new URL("/index.html", url), request)));
    return env.ASSETS.fetch(request);
  },
};
