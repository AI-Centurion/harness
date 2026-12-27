import { request as http } from "node:http";
import { request as https } from "node:https";

// What a proxy says in front of a server that is not up yet.
const NOT_UP = [502, 503, 504];

// Whether a server answers at `url`, whatever the page's status. Any certificate will do, as a development server's often is.
export function answers(url) {
  return new Promise((resolve) => {
    const ask = url.startsWith("https:") ? https : http;
    const request = ask(url, { rejectUnauthorized: false, timeout: 2000 }, (response) => {
      resolve(!NOT_UP.includes(response.statusCode));
      request.destroy();
    });
    request.on("timeout", () => request.destroy());
    request.on("error", () => resolve(false));
    request.on("close", () => resolve(false));
    request.end();
  });
}
