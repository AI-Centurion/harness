import { useState } from "react";
import { invoke } from "../transport";
import { CopyIcon } from "../CopyIcon";
import { openLink, type SetupCheck } from "../util";
import { SessionTerminal } from "../terminal";
import { BackupOffer } from "./BackupOffer";
import { MainTokenStep } from "./MainTokenStep";

// The method Anthropic's install page marks Recommended for macOS, and that page.
const CLAUDE_INSTALL = "curl -fsSL https://claude.ai/install.sh | bash";
const CLAUDE_INSTALL_DOCS = "https://code.claude.com/docs/en/setup";

const SETUP_LABELS: Record<string, string> = {
  claude: "Claude Code",
  "claude auth login": "Claude Code signed in",
  tmux: "tmux, which keeps sessions running",
  git: "git",
  gh: "GitHub CLI (gh)",
  "gh auth login": "GitHub CLI signed in",
};

// Checklist items the temporary Claude Code session takes care of; the GitHub sign-in comes after it.
const SESSION_ITEMS = ["claude auth login", "tmux", "git", "gh"];

// The first-start setup in the main area of the Mac window, one step at a time, each moved on by the app's own check:
// how to install Claude Code while it is missing; then a temporary Claude Code session, where the user signs in to
// Claude Code and which installs the missing programs; then `gh auth login`. A checklist shows what is found. Once all of
// it is, a token for the main Claude account, which can be skipped; then `onDone`.
export function Setup({ check, onDone }: { check: SetupCheck; onDone: () => void }) {
  const [copied, setCopied] = useState(false);
  // The terminal whose program exited (/exit, a crash, or a sign-in that stopped); a new run number starts it again.
  const [ended, setEnded] = useState<string | null>(null);
  const [run, setRun] = useState(0);
  const missing = check.items.filter((i) => !i.found).map((i) => i.name);
  if (missing.length === 0) return <MainTokenStep onDone={onDone} />;
  if (missing.includes("claude"))
    return (
      <div className="setup">
        <h2>Install Claude Code</h2>
        <p>Harness runs every session in Claude Code, which is not installed on this Mac.</p>
        <p>Open the Terminal app, paste this command and press Return:</p>
        <div className="setup-command">
          <code>{CLAUDE_INSTALL}</code>
          <button
            aria-label={copied ? "Copied" : "Copy"}
            title={copied ? "Copied" : "Copy"}
            onClick={() => navigator.clipboard.writeText(CLAUDE_INSTALL).then(() => setCopied(true), () => {})}
          >
            <CopyIcon done={copied} />
          </button>
        </div>
        <p className="muted">
          From Anthropic's{" "}
          <a href={CLAUDE_INSTALL_DOCS} onClick={(e) => (e.preventDefault(), invoke("open_url", { url: CLAUDE_INSTALL_DOCS }).catch(() => {}))}>
            Claude Code install page
          </a>
          . This page moves on by itself once Claude Code is installed.
        </p>
        <BackupOffer choice={check.backup} />
      </div>
    );
  const gh = !missing.some((m) => SESSION_ITEMS.includes(m));
  const key = `${gh ? "gh" : "session"}-${run}`;
  return (
    <div className="setup setup-session">
      <div className="setup-head">
        {gh ? (
          <>
            <h2>Sign in to GitHub</h2>
            <p>Answer the questions below, then finish in the browser it opens. This page moves on by itself once you are signed in.</p>
          </>
        ) : (
          <>
            <h2>Finish setting up this Mac</h2>
            <p>
              A temporary Claude Code session installs what Harness still needs. When it asks you to sign in to Claude Code,
              sign in here, and answer its questions yourself. It closes by itself once everything it handles is found.
            </p>
          </>
        )}
        <ul className="setup-list">
          {check.items.map((i) => (
            <li key={i.name} className={i.found ? "found" : undefined}>
              <span aria-hidden>{i.found ? "✓" : "○"}</span> {SETUP_LABELS[i.name] ?? i.name}
              <span className="sr-only">{i.found ? ": found" : ": missing"}</span>
            </li>
          ))}
        </ul>
        <BackupOffer choice={check.backup} />
        {ended === key && (
          <p className="setup-ended">
            {gh ? "The GitHub sign-in ended. If it did not finish, start it again." : "The setup session ended."}{" "}
            <button onClick={() => setRun((r) => r + 1)}>Start it again</button>
          </p>
        )}
      </div>
      <SessionTerminal
        key={key}
        setup={gh ? "gh" : missing}
        shown
        onLink={openLink}
        onExit={() => setEnded(key)}
      />
    </div>
  );
}
