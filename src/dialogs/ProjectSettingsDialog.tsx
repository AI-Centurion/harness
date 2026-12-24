import { useState } from "react";
import { invoke } from "../transport";
import { DictatedTextarea } from "../dictation";
import { type Account, baseName, type PrVisibility, type Project } from "../util";
import { SettingsForm } from "../settings";
import { DependabotSettings } from "./DependabotSettings";
import { PrVisibilitySettings, sameChoices } from "./PrVisibilitySettings";

// The account choice that means Automatic; accounts::AUTO in Rust.
export const AUTO = "@auto";
// `account` is AUTO, "" for the main login, or a saved account's name; `accounts` are the saved ones to choose from.
type ProjectSettings = {
  instructions: string;
  account: string;
  accounts: Account[];
  prVisibility: Record<string, PrVisibility>;
  dependabot: { on: boolean; overrides: Record<string, boolean> };
};

// The queue item that asks a worker to move a project's instructions into its repository's CLAUDE.md.
const moveToClaudeMdPrompt = (path: string, text: string) => `Please add the standing instructions below to the CLAUDE.md at the root of the repository in ${path}. Create CLAUDE.md if it does not exist.

Background: the user wrote these instructions in the Harness app, which until now added them to the startup rules of every Claude Code session it started in this project, so you may recognise them from your own rules. They are not in CLAUDE.md yet. The app has now removed them from its settings, so CLAUDE.md will be the only place they live.

- Put each instruction where it fits in the file's existing sections instead of appending everything at the end. Keep the user's wording unless it must change to fit.
- Leave out anything CLAUDE.md already says.
- Work as you normally do: make the change on a new branch, open a pull request, and leave the merge to the user.

The instructions are everything between the BEGIN and END lines:

----- BEGIN INSTRUCTIONS -----
${text}
----- END INSTRUCTIONS -----`;

// `onAccount` stores a changed account, `onPrVisibility` changed per-folder pull request choices, `onDependabotPrs` a
// changed Dependabot switch or per-folder choice.
export function ProjectSettingsDialog({
  project,
  busy,
  onAccount,
  onPrVisibility,
  onDependabotPrs,
  onClose,
}: {
  project: Project;
  // The account, pull request or Dependabot change is saving, so their controls are disabled until it ends.
  busy: boolean;
  onAccount: (account: string) => Promise<void>;
  onPrVisibility: (visibility: Record<string, PrVisibility>) => Promise<void>;
  onDependabotPrs: (on: boolean, overrides: Record<string, boolean>) => Promise<void>;
  onClose: () => void;
}) {
  const [choice, setChoice] = useState<string | null>(null);
  const [moving, setMoving] = useState(false);
  const [moveError, setMoveError] = useState<string | null>(null);
  const [moved, setMoved] = useState(false);
  const target = project.project_contexts.find((f) => f.path === choice) ?? project.project_contexts[0];

  async function move(settings: ProjectSettings, setSettings: (s: ProjectSettings) => void) {
    if (!target) return;
    setMoving(true);
    setMoveError(null);
    setMoved(false);
    try {
      await invoke("add_queue_item", { project: project.id, text: moveToClaudeMdPrompt(target.path, settings.instructions), images: [] });
    } catch (e) {
      setMoveError(String(e));
      setMoving(false);
      return;
    }
    setMoved(true);
    setSettings({ ...settings, instructions: "" });
    try {
      await invoke("save_project_settings", { id: project.id, instructions: "" });
    } catch (e) {
      setMoveError(`Added to the queue, but clearing the saved instructions failed: ${e}`);
    }
    setMoving(false);
  }

  return (
    <SettingsForm
      title={`${project.name} settings`}
      load={() =>
        Promise.all([
          invoke<{ instructions: string }>("get_project_settings", { id: project.id }),
          invoke<Account[]>("list_claude_accounts"),
        ]).then(([s, accounts]) => ({
          ...s,
          account: project.automatic ? AUTO : project.account ?? "",
          accounts,
          prVisibility: project.pr_visibility,
          dependabot: { on: project.dependabot_prs, overrides: project.dependabot_overrides },
        }))
      }
      save={async (s) => {
        await invoke("save_project_settings", { id: project.id, instructions: s.instructions });
        if (s.account !== (project.automatic ? AUTO : project.account ?? "")) await onAccount(s.account);
        if (!sameChoices(s.prVisibility, project.pr_visibility)) await onPrVisibility(s.prVisibility);
        if (s.dependabot.on !== project.dependabot_prs || !sameChoices(s.dependabot.overrides, project.dependabot_overrides))
          await onDependabotPrs(s.dependabot.on, s.dependabot.overrides);
      }}
      onClose={onClose}
      actions={(settings, setSettings) => (
        <span className="settings-move">
          {project.project_contexts.length > 1 && (
            <select aria-label="Folder whose CLAUDE.md gets the text" value={target?.path} onChange={(e) => setChoice(e.target.value)}>
              {project.project_contexts.map((o) => (
                <option key={o.path} value={o.path}>
                  {baseName(o.path)}
                </option>
              ))}
            </select>
          )}
          <button
            className="close"
            disabled={!target || !settings?.instructions.trim() || moving}
            onClick={() => settings && move(settings, setSettings)}
          >
            {moving ? "Adding…" : "Move to CLAUDE.md"}
          </button>
        </span>
      )}
    >
      {(settings, setSettings) => (
        <>
          <h3 id="instructions-title">Project-specific instructions</h3>
          <p id="instructions-help" className="muted">
            These instructions are given to every agent Harness starts in this project, after the app-wide rules.
          </p>
          <p id="instructions-running" className="muted">
            Agents that are already running keep the instructions they were started with.
          </p>
          <DictatedTextarea
            aria-labelledby="instructions-title"
            aria-describedby="instructions-help instructions-running"
            spellCheck={false}
            // Read-only, not disabled, while loading, so showModal still puts focus here.
            readOnly={!settings}
            value={settings?.instructions ?? ""}
            onValue={(instructions) => settings && setSettings({ ...settings, instructions })}
          />
          {project.project_contexts.length === 0 && <p className="muted">Add a folder to this project to move the text.</p>}
          <p className="muted" role="status">
            {moved && "Added to the queue. Its agent will open a pull request that adds this to CLAUDE.md."}
          </p>
          {moveError && <p className="error">{moveError}</p>}
          <div className="settings-row">
            <label>
              Account{" "}
              <select
                aria-describedby="account-help"
                disabled={!settings || busy}
                value={settings?.account ?? ""}
                onChange={(e) => settings && setSettings({ ...settings, account: e.target.value })}
              >
                <option value={AUTO}>Automatic</option>
                <option value="">Main login</option>
                {settings?.accounts.map((a) => (
                  <option key={a.name} value={a.name}>
                    {a.kind === "deepseek" ? `${a.name} (DeepSeek)` : a.name}
                  </option>
                ))}
              </select>
            </label>
          </div>
          {settings && settings.account !== AUTO && (
            <p className="muted" role="status">
              This project will always use {settings.account || "Main login"} and never switch to a backup account when it
              reaches its usage limit.
            </p>
          )}
          <p id="account-help" className="muted">
            Automatic starts sessions on the first account below its switch threshold (set in Settings → Accounts) and
            moves to the next when one reaches it; the project's menu turns it on or off too. Agents already running keep their account; the ones started
            after saving use the new one. Sessions on an added account cannot use Remote Control or the claude.ai connectors,
            publish artifacts, or load the skills of your claude.ai account; those on Main login can.
          </p>
          <PrVisibilitySettings
            folders={project.project_contexts}
            choices={settings?.prVisibility}
            disabled={busy}
            onChange={(prVisibility) => settings && setSettings({ ...settings, prVisibility })}
          />
          <DependabotSettings
            folders={project.project_contexts}
            value={settings?.dependabot}
            disabled={busy}
            onChange={(dependabot) => settings && setSettings({ ...settings, dependabot })}
          />
        </>
      )}
    </SettingsForm>
  );
}
