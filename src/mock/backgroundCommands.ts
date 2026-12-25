// The commands agents left running in the background on this Mac (sessions/background.rs): in busy-queue, the worker
// of dark-mode-toggle waits on its pull request's checks and the long-design-talk conversation runs a server, both
// rows with a spinner. The other sessions and scenarios have none.
import type { BackgroundCommand } from "../backgroundCommands/BackgroundCommandsMenu";

type Args = Record<string, unknown>;

const COMMANDS: Record<string, BackgroundCommand[]> = {
  "sid-dark-mode-toggle": [
    { task_id: "b7k2m9", description: "Wait for the pull request's checks to finish", command: "harness-command pr --wait", started_at: "2026-12-01T11:54:10Z" },
  ],
  "sid-long-design-talk": [
    { task_id: "c3p8q1", description: "Start the Vite dev server for the mock back end", command: "npm run mock -- --port 1430 --strictPort", started_at: "2026-12-01T11:41:02Z" },
  ],
};

const OUTPUT: Record<string, string> = {
  b7k2m9: ["Waiting for the checks of pull request #42…", "  rust: in progress", "  ui: passed", "  e2e: queued"].join("\n"),
  c3p8q1: ["", "  VITE v7.1.4  ready in 412 ms", "", "  ➜  Local:   http://localhost:1430/mock.html", "  ➜  press h + enter to show help"].join("\n"),
};

export function backgroundCommandAnswers(busy: boolean) {
  return {
    background_commands: (a: Args) => (busy ? (COMMANDS[a.transcript as string] ?? []) : []),
    background_command_output: (a: Args) => {
      if (!busy || !OUTPUT[a.taskId as string]) throw "This command no longer runs.";
      return OUTPUT[a.taskId as string];
    },
  };
}
