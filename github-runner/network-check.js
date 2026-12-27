// Run by the workflow before anything else: asks the Mac for another runner when this one's network allows no direct
// link (public-port.js). The Mac answers whether another takes over; this run then ends, having done nothing. Prints no
// address: the log of a public repository is public.
import { appendFileSync } from "node:fs";
import { keyPair, runPrivateKey } from "./key.js";
import { portsDiffer } from "./public-port.js";
import { openTunnel, relayAddress } from "./tunnel.js";

const ANSWER_WITHIN = 45_000;

async function replaced({ RUNNER_SECRET, RUN_ID, MAC_KEY }) {
  if (!(await portsDiffer().catch(() => false))) return false;
  const device = await keyPair(runPrivateKey(RUNNER_SECRET, RUN_ID));
  const hello = { run: RUN_ID, portsDiffer: true };
  const opened = openTunnel({ url: relayAddress(process.env), macKey: Buffer.from(MAC_KEY, "base64url"), device, hello, receive: () => {}, closed: () => {} });
  const late = new Promise((resolve) => setTimeout(resolve, ANSWER_WITHIN));
  const tunnel = await Promise.race([opened, late]).catch(() => undefined);
  return !!tunnel?.answer.replaced;
}

const over = await replaced(process.env);
console.log(over ? "Another runner takes over, as this one's network allows no direct link." : "This runner carries on.");
appendFileSync(process.env.GITHUB_OUTPUT, `replaced=${over}\n`);
process.exit(0);
