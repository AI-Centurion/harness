// The run's files on the runner. Claude's output and errors, its session file and its report go to the Mac; the inbox,
// and the session file to resume, come from it. Both ends count in bytes of the file, so a new connection carries on
// from what the other side has.
import { appendFileSync, closeSync, mkdirSync, openSync, readFileSync, readSync, statSync } from "node:fs";
import { dirname, join } from "node:path";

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

export function runFiles(folder, transcript) {
  const paths = {
    inbox: join(folder, "inbox.jsonl"),
    outbox: join(folder, "outbox.jsonl"),
    errors: join(folder, "stderr.log"),
    report: join(folder, "report.md"),
    transcript,
  };
  return {
    paths,
    has: () => ({ inbox: sizeOf(paths.inbox), transcript: sizeOf(transcript) }),
    // Adds what the Mac sent to the inbox or the session file.
    append({ file, at }, body) {
      if ((file !== "inbox" && file !== "transcript") || at !== sizeOf(paths[file])) throw new Error(`The Mac's ${file} does not follow this one.`);
      mkdirSync(dirname(paths[file]), { recursive: true });
      appendFileSync(paths[file], body);
    },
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
    heldAll: (held) => ["transcript", "outbox", "errors"].every((file) => held[file] >= sizeOf(paths[file])),
  };
}
