// The run's files on the runner. Claude's output and errors, its session file and its report go to the Mac; the inbox,
// the images it names, and the session file to resume, come from it. Both ends count in bytes of the file, so a new
// connection carries on from what the other side has.
import { appendFileSync, closeSync, mkdirSync, openSync, readFileSync, readSync, statSync } from "node:fs";
import { dirname, join } from "node:path";
import { imageSizes, isPlainName, withRunnerPaths } from "./images.js";

// The most of a file one message carries, and the most messages sent at once: under what the relay takes a second.
export const CHUNK = 60_000;
const MOST_AT_ONCE = 20;

export const sizeOf = (path) => statSync(path, { throwIfNoEntry: false })?.size ?? 0;

// Up to CHUNK bytes of the file from `at`.
export function readFrom(path, at) {
  const length = Math.min(sizeOf(path) - at, CHUNK);
  if (length <= 0) return Buffer.alloc(0);
  const file = openSync(path, "r");
  try {
    const bytes = Buffer.alloc(length);
    return bytes.subarray(0, readSync(file, bytes, 0, length, at));
  } finally {
    closeSync(file);
  }
}

// The largest copy of the first request the Mac takes (src-tauri/src/remote/runner/files.rs `MOST_PROMPT_COPY`).
const MOST_PROMPT_COPY = 4 * 1024 * 1024;

// `macAttachments`: the Mac's attachments folder, whose images it sends.
export function runFiles(folder, transcript, macAttachments) {
  const paths = {
    // Where the proxy keeps the copies of the first request, outside the folder claude may read and write.
    captures: `${folder}-prompt-captures`,
    inbox: join(folder, "inbox.jsonl"),
    outbox: join(folder, "outbox.jsonl"),
    errors: join(folder, "stderr.log"),
    report: join(folder, "report.md"),
    images: join(folder, "images"),
    transcript,
  };
  // Each image the Mac could not send, and why.
  const failedImages = new Map();
  const received = ({ file, name }) => {
    if (file === "inbox" || file === "transcript") return paths[file];
    if (file === "image" && isPlainName(name)) return join(paths.images, name);
  };
  return {
    paths,
    has: () => ({ inbox: sizeOf(paths.inbox), transcript: sizeOf(transcript), images: imageSizes(paths.images) }),
    // Adds what the Mac sent to the inbox, an image or the session file.
    append(header, body) {
      const path = received(header);
      if (!path || header.at !== sizeOf(path)) throw new Error(`The Mac's ${header.file} does not follow this one.`);
      mkdirSync(dirname(path), { recursive: true });
      appendFileSync(path, body);
    },
    imageFailed({ name, reason }) {
      if (isPlainName(name)) failedImages.set(name, String(reason));
    },
    // Whole lines of the inbox as claude is given them.
    withRunnerPaths: (lines) => withRunnerPaths(lines, macAttachments, paths.images, failedImages),
    // Sends what the Mac does not have, `held` counting it; true once it has been sent everything there is.
    sendNew(held, send) {
      let sent = 0;
      for (const file of ["transcript", "outbox", "errors"]) {
        for (let bytes; sent < MOST_AT_ONCE && (bytes = readFrom(paths[file], held[file])).length; sent++) {
          send({ op: "append", file, at: held[file] }, bytes);
          held[file] += bytes.length;
        }
      }
      return sent < MOST_AT_ONCE;
    },
    report: () => (sizeOf(paths.report) ? readFileSync(paths.report) : null),
    // The proxy's copies of session `session`'s first request, as it came in and as it was sent on, in one body for
    // the Mac with the header that splits it; null until both are there, or when one is too large for the Mac.
    promptCopies(session) {
      const [before, after] = ["in", "out"].map((copy) => join(paths.captures, `${session}.${copy}.json`));
      if (!sizeOf(after) || sizeOf(before) > MOST_PROMPT_COPY || sizeOf(after) > MOST_PROMPT_COPY) return null;
      const bytes = [readFileSync(before), readFileSync(after)];
      return { header: { op: "prompt", session, before: bytes[0].length }, body: Buffer.concat(bytes) };
    },
    heldAll: (held) => ["transcript", "outbox", "errors"].every((file) => held[file] >= sizeOf(paths[file])),
  };
}
