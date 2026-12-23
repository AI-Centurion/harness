// Where an item's worker runs: the last `Worker location: …` line of the item's text, read and written by the same rule
// as the back end (src-tauri/src/queue/worker_location.rs). No such line means the Mac.
export type WorkerLocation = "GitHub" | "Mac";

// The place `line` names, in lower case, when it is a `Worker location: …` line. Markdown around it does not count.
function lineLocation(line: string) {
  const colon = line.indexOf(":");
  const bare = (s: string) => s.replace(/^[\s*_.-]+|[\s*_.-]+$/g, "").toLowerCase();
  return colon >= 0 && bare(line.slice(0, colon)) === "worker location" ? bare(line.slice(colon + 1)) : null;
}

export function workerLocation(text: string): WorkerLocation {
  const last = text.split("\n").map(lineLocation).filter((l) => l !== null).at(-1);
  return last?.startsWith("github") ? "GitHub" : "Mac";
}

// `text` with its last location line saying `location`, or with that line added at the end when it has none.
export function withWorkerLocation(text: string, location: WorkerLocation) {
  const line = `Worker location: ${location}`;
  const lines = text.split("\n");
  const last = lines.map((l) => lineLocation(l) !== null).lastIndexOf(true);
  if (last < 0) return `${text.trimEnd()}\n\n${line}`.trimStart();
  lines[last] = line;
  return lines.join("\n");
}
