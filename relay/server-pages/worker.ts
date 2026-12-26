// The address a phone opens servers at, on the owner's Cloudflare account beside the relay (own_relay/deploy.rs deploys
// both). A server's pages are untrusted, so they are kept off the phone page's address. This worker serves only the
// fixed files that show them (sw.js, open.html): the pages themselves come through the relay, encrypted from the Mac
// to the phone, so Cloudflare can read neither them nor their paths.
import { servesRoom } from "../src/owner";
import { ROOM_NAME } from "../src/protocol";

interface Env {
  ASSETS: Fetcher;
  OWNER_ROOM?: string;
  RELAY_ORIGIN?: string;
}

const OURS = "/__harness/";
const PAGES: Record<string, string> = { "/__harness/open": "/__harness/open.html", "/__harness/closed": "/__harness/closed.html" };

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    const url = new URL(request.url);
    // The relay and room are this worker's own, so no link can point the page at others.
    if (url.pathname === "/__harness/relay.json") {
      const room = env.OWNER_ROOM ?? "";
      if (!ROOM_NAME.test(room) || !servesRoom(env.OWNER_ROOM, room)) return new Response("No relay.", { status: 404 });
      return Response.json({ origin: env.RELAY_ORIGIN, room }, { headers: { "Cache-Control": "no-store" } });
    }
    if (!url.pathname.startsWith(OURS)) return new Response("Open the server again from Harness on this phone.", { status: 404 });
    const file = await env.ASSETS.fetch(new Request(new URL(PAGES[url.pathname] ?? url.pathname, url), request));
    const answer = new Response(file.body, file);
    answer.headers.set("Cache-Control", "no-cache");
    answer.headers.set("Referrer-Policy", "no-referrer");
    if (url.pathname === "/__harness/sw.js") answer.headers.set("Service-Worker-Allowed", "/");
    if (url.pathname in PAGES) answer.headers.set("Content-Security-Policy", "frame-ancestors 'none'");
    return answer;
  },
};
