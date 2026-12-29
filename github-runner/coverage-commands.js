// Which commands measure a repository's coverage, and how `harness-command coverage` runs one in a folder for an LCOV
// file without installing anything.
import { spawnSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

/** The kinds of code a coverage command measures, each with the names of its files. */
const KINDS = {
  rust: { name: "Rust", files: /\.rs$/ },
  ui: { name: "JavaScript or TypeScript", files: /\.([cm]?[jt]sx?|vue|svelte)$/ },
};

const RUST_COVERAGE = "cargo llvm-cov --workspace";
const UI_COVERAGE = "npm run coverage";
const PROGRAMS = ["cargo", "npm", "npx", "pnpm", "yarn", "bun"];

/** The coverage commands of the repository at `root` whose kind of code is among the `changed` files, each with its kind,
 * and why none was when there are none. The project's CLAUDE.md names a command first; otherwise `cargo llvm-cov
 * --workspace` for a Cargo project and `npm run coverage` for a `coverage` script in package.json. */
export function coverageCommands(root, changed) {
  const named = claudeMdCommands(root);
  const found = [...named];
  if (!found.some((c) => c.kind === "rust") && existsSync(join(root, "Cargo.toml"))) found.push({ command: RUST_COVERAGE, kind: "rust" });
  if (!found.some((c) => c.kind === "ui") && packageScripts(root).coverage) found.push({ command: UI_COVERAGE, kind: "ui" });
  if (!found.length) return { commands: [], reason: "the project has no coverage command: CLAUDE.md names none, and it has neither a Cargo.toml nor a coverage script in package.json." };
  const commands = found.filter(({ kind }) => changed.some((file) => KINDS[kind].files.test(file)));
  const kinds = [...new Set(found.map(({ kind }) => KINDS[kind].name))].join(" or ");
  return { commands, reason: commands.length ? null : `no changed file is ${kinds} code, which ${found.map((c) => `\`${c.command}\``).join(" and ")} measure.` };
}

/** The commands in backquotes on the lines of `root`'s CLAUDE.md that speak of coverage, such as `cargo llvm-cov`. */
function claudeMdCommands(root) {
  const file = join(root, "CLAUDE.md");
  if (!existsSync(file)) return [];
  const lines = readFileSync(file, "utf8").split("\n").filter((line) => /coverage/i.test(line));
  const spans = lines.flatMap((line) => [...line.matchAll(/`([^`]+)`/g)].map((m) => m[1].trim()));
  const commands = spans.filter((span) => PROGRAMS.includes(span.split(/\s+/)[0]) && /cov|c8|nyc/.test(span));
  return [...new Set(commands)].map((command) => ({ command, kind: command.startsWith("cargo ") ? "rust" : "ui" }));
}

function packageScripts(folder) {
  try {
    const { scripts = {} } = JSON.parse(readFileSync(join(folder, "package.json"), "utf8"));
    return scripts;
  } catch {
    return {};
  }
}

/** How to run `command` in `folder` so that it writes an LCOV file into `output`: the shell command and the file. Throws
 * with the reason when it cannot run here: its tool is missing, or Harness does not know where it writes LCOV. */
export function lcovRun(command, folder, output) {
  const file = join(output, "lcov.info");
  if (command.startsWith("cargo llvm-cov")) {
    requireLlvmCov(folder);
    return { shell: `${command} --lcov --output-path ${quoted(file)}`, file };
  }
  const script = command.match(/^(?:npm|pnpm|yarn|bun) run (\S+)$/)?.[1];
  // A script package.json does not have reads as "undefined", which runs nothing Harness knows.
  const runs = String(script ? packageScripts(folder)[script] : command);
  const extra = script && !command.startsWith("yarn") ? " --" : "";
  if (/\bvitest\b/.test(runs)) {
    requireNodePackages(folder, ["vitest"], /^coverage-/, "@vitest");
    return { shell: `${command}${extra} --coverage.enabled --coverage.reporter=lcov --coverage.reportsDirectory=${quoted(output)}`, file };
  }
  if (/\bjest\b/.test(runs)) {
    requireNodePackages(folder, ["jest"]);
    return { shell: `${command}${extra} --coverage --coverageReporters=lcov --coverageDirectory=${quoted(output)}`, file };
  }
  throw new Error("it runs neither cargo llvm-cov, Vitest nor Jest, so Harness does not know how to have it write LCOV.");
}

function requireLlvmCov(folder) {
  const ran = (program, args) => spawnSync(program, args, { cwd: folder, stdio: ["ignore", "pipe", "pipe"], encoding: "utf8" });
  if (ran("cargo", ["llvm-cov", "--version"]).status !== 0) throw new Error("cargo-llvm-cov is not installed here, and Harness installs no tool.");
  const components = ran("rustup", ["component", "list", "--installed"]);
  if (components.status === 0 && !/llvm-tools/.test(components.stdout)) throw new Error("the Rust component llvm-tools is not installed here, and Harness installs no tool.");
}

/** Throws unless `folder`'s node_modules has each of `packages` and, when `pattern` is given, a package of scope `scope`
 * whose name matches it, as Vitest asks to install its coverage package when there is none. */
function requireNodePackages(folder, packages, pattern, scope) {
  const modules = join(folder, "node_modules");
  if (!existsSync(modules)) throw new Error("node_modules is missing: run npm ci first, as Harness installs nothing.");
  const missing = packages.filter((name) => !existsSync(join(modules, name)));
  if (missing.length) throw new Error(`${missing.join(", ")} is not installed in node_modules, and Harness installs nothing.`);
  if (pattern && !(existsSync(join(modules, scope)) && readdirSync(join(modules, scope)).some((name) => pattern.test(name)))) {
    throw new Error(`no ${scope}/coverage-* package is installed in node_modules, and Harness installs nothing.`);
  }
}

/** `text` as one word for sh. */
export const quoted = (text) => `'${text.replaceAll("'", "'\\''")}'`;
