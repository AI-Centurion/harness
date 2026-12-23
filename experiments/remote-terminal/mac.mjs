// Stands where a worker's `claude` does: what Harness writes to stdin goes to the claude on the runner, and what that
// one prints comes out on stdout. Usage: node mac.mjs <settings file> <launch file> <report file>
import { writeFileSync } from "node:fs";
import { inBase64Chunks } from "./frames.mjs";
import { launchOfWorker } from "./launch.mjs";
import { claimRoom } from "./room.mjs";

const [settingsFile, launchFile, reportFile] = process.argv.slice(2);
const waitingInput = [];
let runner;

const sendInput = (bytes) => inBase64Chunks(bytes, (chunk) => (runner ? runner.send({ input: chunk }) : waitingInput.push(chunk)));
const end = (reason) => {
  console.error(reason);
  process.exit(0);
};

claimRoom(settingsFile, {
  onRunner(channel) {
    runner = channel;
    runner.send({ start: launchOfWorker(launchFile) });
    for (const chunk of waitingInput.splice(0)) runner.send({ input: chunk });
  },
  onMessage({ output, report, error }) {
    if (error) process.stderr.write(error);
    if (output) process.stdout.write(Buffer.from(output, "base64"));
    if (report) writeFileSync(reportFile, report);
  },
  onEnd: end,
});

process.stdin.on("data", sendInput);

