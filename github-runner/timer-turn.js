// Gives a started claude its one message and waits for it to end.
import { createInterface } from "node:readline";

const DENIED = "Nobody can answer during a timer's run. Go on without it, or say in a finding what you could not check.";

const deny = (request) => ({
  type: "control_response",
  response: { subtype: "success", request_id: request.request_id, response: { behavior: "deny", message: DENIED } },
});

// Resolves with null when claude finished its work, else with why it failed: never with anything claude said, as the
// reason goes into the Actions log.
export function runTurn(claude, message) {
  const send = (sent) => claude.stdin.write(`${JSON.stringify(sent)}\n`);
  let result;
  createInterface({ input: claude.stdout }).on("line", (line) => {
    const said = parsed(line);
    if (said?.type === "control_request") send(deny(said));
    if (said?.type !== "result") return;
    result = said;
    claude.stdin.end();
  });
  send({ type: "user", message: { role: "user", content: message } });
  return new Promise((resolve) => {
    claude.on("error", () => resolve("Claude could not be started."));
    claude.on("close", (code) => resolve(failure(result, code)));
  });
}

function parsed(line) {
  try {
    return JSON.parse(line);
  } catch {
    return undefined;
  }
}

function failure(result, code) {
  if (!result) return `Claude ended with code ${code} before it finished.`;
  if (result.is_error) return `Claude failed: ${result.subtype}${result.api_error_status ? `, the API answered ${result.api_error_status}` : ""}.`;
  return code === 0 ? null : `Claude ended with code ${code}.`;
}
