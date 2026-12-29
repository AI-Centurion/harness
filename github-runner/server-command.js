// `harness-command server` on a runner, with the Mac's arguments (harness-core/src/servers/cli.rs). It runs in Claude's
// sandbox, so it asks main.js to act (servers.js) and prints the answer.
import { dirname, join } from "node:path";
import { pathToFileURL } from "node:url";
import { ask } from "./requests.js";
import { REQUESTS } from "./servers.js";

const USAGE = 'Usage: harness-command server [--user-facing] [--wait] <name> <url> "<command>" | server stop <name>';
const LONGEST = 100_000;

export function parse(args) {
  if (args.length === 2 && args[0] === "stop") return { stop: args[1] };
  if (args.includes("--database")) throw new Error("--database is not available on a GitHub runner: the runner and its databases are deleted when the task ends.");
  const flags = ["--user-facing", "--wait"];
  const [name, url, command, ...more] = args.filter((a) => !flags.includes(a));
  if (command === undefined || more.length) throw new Error(USAGE);
  return { name, url, command, userFacing: args.includes(flags[0]), wait: args.includes(flags[1]) };
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  try {
    const requests = join(dirname(process.env.WORKER_REPORT_FILE), REQUESTS);
    console.log(await ask(requests, parse(process.argv.slice(2)), { longest: LONGEST, unanswered: "Harness's program on this runner did not answer." }));
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
