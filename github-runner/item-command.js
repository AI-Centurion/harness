// `harness-command item tick <number> "<box text>"` and `harness-command item open-boxes <number>` on a runner, with
// the Mac's arguments and output (harness-core cli.rs). It runs in Claude's sandbox, so it asks main.js, which asks the
// Mac (item.js), and prints the answer. The Mac reads the number, as `12`, `#12` or `T12`.
import { dirname, join } from "node:path";
import { pathToFileURL } from "node:url";
import { ITEM_REQUESTS } from "./item.js";
import { ask } from "./requests.js";

const TICK_USAGE = 'Usage: harness-command item tick <number> "<box text>"';
const OPEN_BOXES_USAGE = "Usage: harness-command item open-boxes <number>";
const LONGEST = 60_000;
const NOT_ANSWERED = `The Mac did not answer within ${LONGEST / 1000} seconds: it may be asleep or offline.`;

export function parse(args) {
  const [verb, number, ...rest] = args;
  if (verb === "tick") {
    if (number === undefined || rest.length !== 1) throw new Error(TICK_USAGE);
    return { verb, number, text: rest[0] };
  }
  if (verb === "open-boxes") {
    if (number === undefined || rest.length) throw new Error(OPEN_BOXES_USAGE);
    return { verb, number };
  }
  throw new Error(`${TICK_USAGE}\n${OPEN_BOXES_USAGE}`);
}

// What the command says when the Mac does not answer `request` in time.
export function unanswered({ verb, number }) {
  if (verb !== "tick") return `${NOT_ANSWERED} Try again later.`;
  return `${NOT_ANSWERED} The box may or may not be ticked: run \`harness-command item open-boxes ${number}\` to see, and tick it again if it is still open.`;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  try {
    const request = parse(process.argv.slice(2));
    const requests = join(dirname(process.env.WORKER_REPORT_FILE), ITEM_REQUESTS);
    const said = await ask(requests, request, { longest: LONGEST, unanswered: unanswered(request) });
    // A tick says nothing when it works, as on the Mac.
    if (said) console.log(said);
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
