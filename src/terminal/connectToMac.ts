import type { Terminal } from "@xterm/xterm";
import { Channel, invoke } from "../transport";

/** What the first-start setup runs: Claude Code, told to install these missing items; with "gh", `gh auth login`; or with
 * "claude-token", `claude setup-token`, which Settings runs too. */
export type SetupProgram = string[] | "gh" | "claude-token";

type TerminalProgram = { tmuxSession?: string; setup?: SetupProgram };

function openOnMac(id: string, { tmuxSession, setup }: TerminalProgram, term: Terminal, onOutput: InstanceType<typeof Channel<ArrayBuffer>>) {
  const size = { rows: term.rows, cols: term.cols, onOutput };
  if (setup === "gh") return invoke("open_gh_login", size);
  if (setup === "claude-token") return invoke("open_claude_setup_token", size);
  if (setup) return invoke("open_setup_terminal", { missing: setup, ...size });
  return invoke("open_terminal", { id, session: tmuxSession, ...size });
}

/** Runs `program` on the Mac with `term` as its screen and keyboard; returns what closes it. */
export function connectToMac(term: Terminal, program: TerminalProgram, onError: (reason: string) => void, onExit?: () => void) {
  // A fresh id per mount, so a quick remount cannot close the terminal it just opened. The setup terminal's id is
  // fixed in the app, which replaces an open one, so a remount cannot leave a second Claude Code running.
  const id = program.setup ? "setup" : crypto.randomUUID();
  const output = new Channel<ArrayBuffer>();
  let live = true;
  // An empty chunk is the end of output: the program in the terminal exited.
  output.onmessage = (bytes) => {
    const chunk = new Uint8Array(bytes);
    if (!live) return;
    if (chunk.length) term.write(chunk);
    else onExit?.();
  };
  const fail = (e: unknown) => onError(String(e));
  openOnMac(id, program, term, output).then(() => {
    // Catch up on any refit that happened while it was opening.
    invoke("resize_terminal", { id, rows: term.rows, cols: term.cols }).catch(fail);
  }, fail);
  // Ctrl+End before Enter scrolls Claude Code's view to the bottom, so the reply is in sight. Not for the setup shells.
  const typing = term.onData((data) => invoke("write_terminal", { id, data: program.setup ? data : data.replace("\r", "\x1b[1;5F\r") }).catch(fail));
  const resizing = term.onResize(({ rows, cols }) => invoke("resize_terminal", { id, rows, cols }).catch(() => {}));
  return () => {
    live = false;
    typing.dispose();
    resizing.dispose();
    invoke("close_terminal", { id }).catch(() => {});
  };
}
