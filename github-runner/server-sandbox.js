// Keeps a server's command, which runs with the runner's network, away from what would let it act as Claude, as the
// task on GitHub, or as root: other programs' memory and variables, the logins in the home folder, and the sockets of
// Docker and systemd. It may write only to the checkout and the folders tools keep downloads in, as programs outside
// this sandbox read the rest.
import { existsSync, realpathSync, statSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";

const HIDDEN = [".claude", ".config/gh", ".docker", ".ssh"];
const WRITABLE = [".cache", ".npm", ".cargo/registry", ".cargo/git"];
const KEPT_IN_RUN = ["/run/systemd/resolve", "/run/postgresql", "/run/mysqld"];
// Git runs what these name.
const FIXED_IN_CHECKOUT = [".git/config", ".git/hooks"];

// An empty folder over a folder. Anything else is covered by /dev/null, as bwrap cannot put a folder over it: while Claude
// runs a command, its own sandbox leaves an empty file at each of these paths that does not exist.
function hide(path) {
  const real = realpathSync(path);
  return statSync(real).isDirectory() ? ["--tmpfs", real] : ["--ro-bind", "/dev/null", real];
}

export function sandboxed(command, home = homedir(), checkout = process.cwd()) {
  const inHome = (names) => names.map((name) => join(home, name)).filter((path) => existsSync(path));
  const bind = (flag, paths) => paths.flatMap((path) => [flag, path, path]);
  return [
    "bwrap", "--unshare-pid", "--die-with-parent", "--new-session",
    "--ro-bind", "/", "/", "--dev-bind", "/dev", "/dev", "--proc", "/proc", "--bind", "/tmp", "/tmp",
    "--tmpfs", "/run", ...bind("--bind-try", KEPT_IN_RUN),
    ...bind("--bind", [...inHome(WRITABLE), checkout]),
    ...bind("--ro-bind-try", FIXED_IN_CHECKOUT.map((name) => join(checkout, name))),
    ...inHome(HIDDEN).flatMap(hide),
    "--chdir", checkout, "--", "bash", "-c", command,
  ];
}
