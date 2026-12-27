// The mock back end's answers about the main login's token: no token until one is saved. Creating one waits for the
// browser, shows a sign-in link and asks for a code after SIGN_IN_LINK_MS, then after APPROVAL_MS the first attempt to
// get that far fails, so Try again can be seen, and later ones save the token. A code sent saves it at once.
import type { Channel } from "@tauri-apps/api/core";
import type { MainTokenProgress } from "../settings/useMainTokenCreation";

type Args = Record<string, unknown>;

export const SIGN_IN_LINK_MS = 1500;
export const APPROVAL_MS = 5000;

export function mainTokenAnswers(): Record<string, (a: Args) => unknown> {
  let saved = false;
  // Whether an attempt has failed yet. Not the first attempt started: React's development mode starts and cancels one.
  let failedOnce = false;
  // Each running attempt's channel and timers, by its run id.
  const running = new Map<unknown, { tell: (p: MainTokenProgress) => void; timers: ReturnType<typeof setTimeout>[] }>();
  const end = (run: unknown, last: MainTokenProgress | null) => {
    const attempt = running.get(run);
    running.delete(run);
    attempt?.timers.forEach(clearTimeout);
    if (attempt && last) attempt.tell(last);
  };
  return {
    main_claude_token_saved: () => saved,
    save_main_claude_token: () => void (saved = true),
    create_main_claude_token: (a) => {
      const channel = a.onProgress as Channel<MainTokenProgress>;
      const tell = (p: MainTokenProgress) => channel.onmessage(p);
      tell({ state: "waiting", signInLink: null, codeAsked: false });
      const timers = [
        setTimeout(() => tell({ state: "waiting", signInLink: "https://claude.ai/oauth/authorize?mock=1", codeAsked: true }), SIGN_IN_LINK_MS),
        setTimeout(() => (failedOnce ? approve(a.run) : fail(a.run)), APPROVAL_MS),
      ];
      running.set(a.run, { tell, timers });
    },
    send_main_claude_token_code: (a) => approve(a.run),
    cancel_main_claude_token: (a) => end(a.run, null),
  };

  function fail(run: unknown) {
    failedOnce = true;
    end(run, { state: "failed", reason: "`claude setup-token` ended without printing a token." });
  }

  function approve(run: unknown) {
    if (!running.has(run)) return;
    saved = true;
    end(run, { state: "saved" });
  }
}
