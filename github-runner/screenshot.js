// `harness-command screenshot` on the runner: takes the arguments of the Mac's (harness-core/src/screenshot.rs) and runs the
// same browser script, with the Playwright that claude-worker-shared.yml installed beside this program.
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { parseArgs } from "node:util";

const USAGE = 'Usage: harness-command screenshot <url> <file> [--phone] [--click "<button text>"]';
const PROGRAM = resolve(import.meta.dirname, "..");

// The browser script's arguments after Playwright's folder, or throws with the usage.
export function pictureArguments(args, folder) {
  let parsed;
  try {
    parsed = parseArgs({ args, allowPositionals: true, options: { phone: { type: "boolean" }, click: { type: "string" } } });
  } catch {
    throw new Error(USAGE);
  }
  const { values, positionals } = parsed;
  const [url, file] = positionals;
  if (positionals.length !== 2 || !/^https?:\/\//.test(url) || !/\.(png|jpe?g)$/i.test(file)) throw new Error(USAGE);
  return [url, resolve(folder, file), values.phone ? "phone" : "desktop", ...(values.click ? [values.click] : [])];
}

// What the worker is told of `page`, the browser script's answer, for the picture saved as `file`; throws when it failed.
export function describePage(page, file) {
  if (page.failed) throw new Error(`The screenshot failed at step "${page.failed}": ${page.error}`);
  const errors = page.consoleErrors.map((error) => `- ${error}`);
  const status = page.status >= 400 ? [`The server answered with status ${page.status}, so this may be an error page.`] : [];
  return [`Saved ${file}`, `Page: ${page.title || "(no title)"}`, ...status, errors.length ? `Console errors (${errors.length}):` : "No console errors.", ...errors].join("\n");
}

if (process.argv[1] === import.meta.filename) {
  try {
    const picture = pictureArguments(process.argv.slice(2), process.cwd());
    const script = readFileSync(join(PROGRAM, "harness-core/src/screenshot/take.js"), "utf8");
    const playwright = join(PROGRAM, "playwright/node_modules/playwright-core");
    const answer = execFileSync(process.execPath, ["--input-type=commonjs", "-e", script, "--", playwright, ...picture], { encoding: "utf8" });
    console.log(describePage(JSON.parse(answer), picture[1]));
  } catch (error) {
    console.error(error.message);
    process.exit(1);
  }
}
