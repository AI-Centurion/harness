// The images the Mac sends ahead of the inbox line that names them (src-tauri/src/remote/runner/images.rs). Each is
// kept in the run's images folder, and claude is given its path there in place of the Mac's, or why it was not sent.
import { existsSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";

// A `<name>.<extension>` with nothing that could reach outside a folder: no slash, and a single dot.
export const isPlainName = (name) => typeof name === "string" && /^[\w-]+\.[\w-]+$/.test(name);

// Each image's file name, and how much of it the runner has.
export function imageSizes(folder) {
  if (!existsSync(folder)) return {};
  return Object.fromEntries(readdirSync(folder).filter(isPlainName).map((name) => [name, statSync(join(folder, name)).size]));
}

// How `text` is written inside a JSON string.
const asJson = (text) => JSON.stringify(text).slice(1, -1);
const escapeRegExp = (text) => text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

// `lines` of the inbox with the runner's path to each image in place of its path in the Mac's attachments folder
// `macFolder`, or a note naming the image and why it was not sent (`failed`: each image's file name and why).
export function withRunnerPaths(lines, macFolder, imagesFolder, failed) {
  const prefix = macFolder && `${asJson(macFolder)}/`;
  if (!prefix || !lines.includes(prefix)) return lines;
  return lines.replace(new RegExp(`${escapeRegExp(prefix)}([\\w.-]+)`, "g"), (path, name) => {
    if (!isPlainName(name)) return path;
    if (failed.has(name)) return asJson(`[Image ${name} could not be sent: ${failed.get(name)}]`);
    if (existsSync(join(imagesFolder, name))) return asJson(join(imagesFolder, name));
    return asJson(`[Image ${name} did not arrive from the Mac.]`);
  });
}

// A function that passes on only whole lines of the bytes it is given, each batch through `rewrite` then to `write`: a message from the
// Mac can end partway through a line, and a line can be longer than one message.
export function wholeLines(rewrite, write) {
  let pieces = [];
  return (bytes) => {
    const end = bytes.lastIndexOf(10) + 1;
    if (!end) return void pieces.push(bytes);
    write(Buffer.from(rewrite(Buffer.concat([...pieces, bytes.subarray(0, end)]).toString("utf8")), "utf8"));
    pieces = [bytes.subarray(end)];
  };
}
