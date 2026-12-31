// `harness-command timer finding|comment|close` in a timer's run on GitHub. It runs in Claude's sandbox, without the
// run's GitHub token, so it asks timer.js, which writes the issue (timer-issues.js), and prints the answer.
import { existsSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { pathToFileURL } from "node:url";
import { ask } from "./requests.js";

export const TIMER_REQUESTS = "timer-requests";
const USAGE = `Usage: harness-command timer finding <file>
       harness-command timer comment <issue number> <file>
       harness-command timer close <issue number> <file>`;
const LONGEST = 60_000;
const UNANSWERED = "GitHub did not answer within 60 seconds. The issue may or may not have been written.";
const NOT_A_TIMER = "Only a timer's run can write findings, and this is not one.";

// Whether `verb` takes an issue's number; throws the usage when the verb or the number of arguments is wrong.
function checkUsage(verb, args) {
  const takesIssue = verb === "comment" || verb === "close";
  if ((verb !== "finding" && !takesIssue) || args.length !== (takesIssue ? 2 : 1)) throw new Error(USAGE);
  return takesIssue;
}

// The issue's number in `arg`, with or without its #.
function readIssueNumber(arg) {
  const issue = Number(arg.replace(/^#/, ""));
  if (!(Number.isInteger(issue) && issue > 0)) throw new Error(`${arg} is not an issue's number.`);
  return issue;
}

function readText(file, read) {
  const text = read(file);
  if (!text.trim()) throw new Error(`${file} is empty.`);
  return text;
}

// The request timer.js acts on: the verb, the issue's number for comment and close, and the file's text.
export function parse([verb, ...args], read = (file) => readFileSync(file, "utf8")) {
  const takesIssue = checkUsage(verb, args);
  const issue = takesIssue ? readIssueNumber(args[0]) : undefined;
  return { verb, issue, text: readText(args.at(-1), read) };
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  try {
    const requests = join(dirname(process.env.WORKER_REPORT_FILE ?? ""), TIMER_REQUESTS);
    if (!existsSync(requests)) throw new Error(NOT_A_TIMER);
    console.log(await ask(requests, parse(process.argv.slice(2)), { longest: LONGEST, unanswered: UNANSWERED }));
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
