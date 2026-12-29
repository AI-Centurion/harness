// How a `harness-command` call on the runner asks main.js to act. Claude's commands run in a sandbox without the
// network main.js has, so the command leaves a request in a file of a folder of the run's own, and main.js, outside the
// sandbox, answers in another file next to it.
import { existsSync, readdirSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { randomUUID } from "node:crypto";
import { join } from "node:path";

// The command's side: leaves `request` in folder `requests` and gives back main.js's answer, or throws its error, or
// `unanswered` once `longest` milliseconds have passed. A request still unanswered then is taken back, so it never
// runs after the command has given up.
export async function ask(requests, request, { longest, unanswered }) {
  const path = join(requests, randomUUID());
  writeFileSync(`${path}.part`, JSON.stringify(request));
  renameSync(`${path}.part`, `${path}.request`);
  for (const until = Date.now() + longest; Date.now() < until; ) {
    if (existsSync(`${path}.answer`)) {
      const answer = JSON.parse(readFileSync(`${path}.answer`, "utf8"));
      rmSync(`${path}.answer`);
      if (answer.failed) throw new Error(answer.failed);
      return answer.said;
    }
    await new Promise((resolve) => setTimeout(resolve, 100));
  }
  rmSync(`${path}.request`, { force: true });
  throw new Error(unanswered);
}

// main.js's side: hands each request that has arrived in folder `requests` to `act`, and writes what it gives back, or
// the error it throws, as the answer.
export function takeRequests(requests, act) {
  for (const file of readdirSync(requests).filter((f) => f.endsWith(".request"))) {
    const path = join(requests, file);
    const text = readFileSync(path, "utf8");
    rmSync(path);
    const answer = (body) => writeAnswer(path, body);
    Promise.resolve()
      .then(() => act(JSON.parse(text)))
      .then((said) => answer({ said }), (error) => answer({ failed: error.message }));
  }
}

function writeAnswer(requestPath, body) {
  const answered = requestPath.replace(/request$/, "answer");
  writeFileSync(`${answered}.part`, JSON.stringify(body));
  renameSync(`${answered}.part`, answered);
}
