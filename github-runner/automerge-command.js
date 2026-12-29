// `harness-command automerge stop "<why>"` on a runner, with the Mac's arguments (harness-core/src/cli/automerge.rs).
// It runs in Claude's sandbox, so it asks main.js, which asks the Mac (automerge.js), and prints the answer.
import { dirname, join } from "node:path";
import { pathToFileURL } from "node:url";
import { AUTOMERGE_REQUESTS } from "./automerge.js";
import { ask } from "./requests.js";

const USAGE = 'Usage: harness-command automerge stop "<why>"';
const LONGEST = 60_000;
const UNREACHABLE = `The Mac did not answer within ${LONGEST / 1000} seconds: it may be asleep or offline, so automerge was not stopped. Try again later, or say in your report that the user has to turn automerge off for this item.`;

export function parse(args) {
  const [verb, reason, ...more] = args;
  if (verb !== "stop" || reason === undefined || more.length) throw new Error(USAGE);
  if (!reason.trim()) throw new Error(`Say why automerge stops, for the user to read. ${USAGE}`);
  return { reason };
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  try {
    const request = parse(process.argv.slice(2));
    const requests = join(dirname(process.env.WORKER_REPORT_FILE), AUTOMERGE_REQUESTS);
    console.log(await ask(requests, request, { longest: LONGEST, unanswered: UNREACHABLE }));
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
