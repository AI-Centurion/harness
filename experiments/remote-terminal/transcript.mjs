// The claude on the runner writes its session file there, and Harness reads it on the Mac: this sends what is added to
// it. Claude Code names the file's folder after the folder it runs in, so it is found by the session id.
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { inBase64Chunks } from "./frames.mjs";

export function sendTranscriptAsItGrows(sessionId, send) {
  const projects = join(homedir(), ".claude/projects");
  let sentBytes = 0;
  setInterval(() => {
    const folder = existsSync(projects) && readdirSync(projects).find((name) => existsSync(join(projects, name, `${sessionId}.jsonl`)));
    if (!folder) return;
    const transcript = readFileSync(join(projects, folder, `${sessionId}.jsonl`));
    inBase64Chunks(transcript.subarray(sentBytes), (chunk) => send({ transcript: chunk }));
    sentBytes = transcript.length;
  }, 1000);
}
