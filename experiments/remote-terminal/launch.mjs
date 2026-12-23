// What the runner needs from the command Harness saved for a worker (`launch-<item>.sh`): its session, model, persona
// and rules. The rules are read here, as the file is on the Mac.
import { readFileSync } from "node:fs";

export function launchOfWorker(launchFile) {
  const command = readFileSync(launchFile, "utf8");
  const flag = (pattern) => command.match(pattern)?.[1];
  return {
    sessionId: flag(/--session-id (\S+)/),
    model: flag(/--model (\S+)/),
    persona: flag(/--agent '([^']+)'/),
    agents: readFileSync(flag(/--agents "\$\(cat '([^']+)'\)"/), "utf8"),
    rules: readFileSync(flag(/--append-system-prompt-file '([^']+)'/), "utf8"),
  };
}
