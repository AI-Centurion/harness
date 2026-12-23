// Stands where a worker's `claude` does: what Harness writes to stdin goes to the claude on the runner, and what that
// one prints comes out on stdout. Usage: node mac.mjs <settings file> <launch file> <report file> <transcript file>
import { appendFileSync, mkdirSync, writeFileSync } from "node:fs";
import { dirname } from "node:path";
import { inBase64Chunks } from "./frames.mjs";
import { launchOfWorker } from "./launch.mjs";
import { claimRoom } from "./room.mjs";

const [settingsFile, launchFile, reportFile, transcriptFile] = process.argv.slice(2);
const waitingInput = [];
let runner;
mkdirSync(dirname(transcriptFile), { recursive: true });
// The runner sends the whole session file, so anything a local claude left there goes.
writeFileSync(transcriptFile, "");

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
  onMessage({ output, report, error, transcript }) {
    if (transcript) appendFileSync(transcriptFile, Buffer.from(transcript, "base64"));
    if (error) process.stderr.write(error);
    if (output) process.stdout.write(Buffer.from(output, "base64"));
    if (report) writeFileSync(reportFile, report);
  },
  onEnd: end,
});

process.stdin.on("data", sendInput);

