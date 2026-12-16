import { useEffect, useRef, useState, type CSSProperties, type FocusEvent, type KeyboardEvent, type MouseEvent, type RefObject } from "react";
import { checkConnection, connection, invoke, isRemote, poll } from "./transport";
import { GitHubIcon } from "./icons";

type UpdateReport = {
  // The running version.
  version: string;
  status:
    | { state: "unchecked" | "up_to_date" | "dev" }
    // Not downloaded yet. notes: what is new in each version after the running one, newest first; empty when the
    // releases say nothing. failed: why the last click could not finish. waiting: why it could not start yet (the
    // download is not uploaded); another click, or the automatic update, tries again.
    | { state: "available"; version: string; notes: ReleaseNotes[]; failed: string | null; waiting: string | null }
    // After a click on the upgrade button. downloaded of size bytes; size is null when GitHub does not list it.
    | { state: "updating"; version: string; downloaded: number; size: number | null }
    | { state: "restarting"; version: string };
};

// published: an ISO date, only in the About dialog's list. items is empty for releases before 0.4.0, which the dialog leaves out.
// latest: only on a group made by byMinor, the newest real version in it (the group's own version is the .0 tag, which may never have been published).
type ReleaseNotes = { version: string; items: string[]; published?: string; latest?: string };

// One entry per major.minor, newest first in and out; items are newest patch first.
export function byMinor(notes: ReleaseNotes[]): ReleaseNotes[] {
  const groups = new Map<string, ReleaseNotes>();
  for (const n of notes) {
    const key = n.version.split(".").slice(0, 2).join(".");
    const g = groups.get(key);
    if (!g) groups.set(key, { version: `${key}.0`, items: [...n.items], published: n.published, latest: n.version });
    else {
      g.items.push(...n.items);
      // Oldest release in the group, or the .0 release, which is the oldest.
      g.published = n.published ?? g.published;
    }
  }
  return [...groups.values()];
}

const REPO = "https://github.com/codeallthethingz/harness-harness";
const openLink = (e: MouseEvent<HTMLAnchorElement>) => (e.preventDefault(), invoke("open_url", { url: e.currentTarget.href }).catch(() => {}));

// Asks for cmd now and every ms after, but not while the page is hidden, so a phone in a pocket does not wake its radio.
function usePoll<T>(cmd: string, ms: number, onAnswer: (answer: T) => void, onError: (e: unknown) => void) {
  useEffect(() => {
    const load = () => document.hidden || poll<T>(cmd).then(onAnswer, onError);
    load();
    const timer = setInterval(load, ms);
    return () => clearInterval(timer);
  }, [cmd, ms]);
}

// After a command that restarts the Mac failed: true when this is the phone and the Mac has gone, since its quitting
// can cut off the answer. The "Can't connect" screen covers that.
async function detectMacGone(trigger: string) {
  if (!isRemote) return false;
  await checkConnection(trigger);
  return !connection.reachable();
}

type Kind = "bug" | "feature" | "chore";
// An item is a pull request title: its Conventional Commit prefix's kind and the title without it. Any prefix but fix
// and feat is a chore. Null for titles with no prefix: the dialogs do not show those.
function kindOf(item: string): { kind: Kind; text: string } | null {
  const m = /^(\w+)(?:\([^)]*\))?!?:\s*(.*)$/.exec(item);
  return m && { kind: m[1] === "fix" ? "bug" : m[1] === "feat" ? "feature" : "chore", text: m[2] };
}
const isBreaking = (item: string) => /^\w+(?:\([^)]*\))?!:/.test(item) || item.includes("BREAKING CHANGE");

type Columns = Record<Kind, string[]>;

// For the About dialog: items sorted into their columns, in the order given.
function byKind(items: string[]): Columns {
  const c: Columns = { feature: [], bug: [], chore: [] };
  for (const item of items) {
    const k = kindOf(item)?.kind;
    if (k) c[k].push(item);
  }
  return c;
}

// Positive when version a is newer than b.
const compareVersions = (a: string, b: string) => {
  const [x, y] = [a, b].map((v) => v.split(".").map(Number));
  return x.map((n, i) => n - (y[i] ?? 0)).find((d) => d !== 0) ?? 0;
};

// For "New since you last looked", newest first: the releases newer than the version running when the dialog was last opened, up to the running one. Empty with no such version.
function sinceSeen(notes: ReleaseNotes[], seen: string | null, running: string): ReleaseNotes[] {
  return seen ? notes.filter((n) => compareVersions(n.version, seen) > 0 && compareVersions(n.version, running) <= 0) : [];
}

// Its prefix picks the icon.
const KIND_ICONS = {
  bug: { label: "Bug fix", d: "M4 4l1 1M8 4L7 5M3 7h6M6 5v6M4 9l-1 1M8 9l1 1M4.5 5h3a1 1 0 011 1v2a2.5 2.5 0 01-5 0V6a1 1 0 011-1z" },
  feature: { label: "Feature", d: "M6 1.5l1.3 3 3.2.3-2.4 2.1.7 3.1L6 8.4 3.2 10l.7-3.1L1.5 4.8l3.2-.3z" },
  chore: { label: "Chore", d: "M6 4a2 2 0 100 4 2 2 0 000-4zM6 1.5v1.5M6 9v1.5M1.5 6H3M9 6h1.5M2.8 2.8l1 1M8.2 8.2l1 1M2.8 9.2l1-1M8.2 3.8l1-1" },
};
function WhatsNewItem({ item }: { item: string }) {
  const k = kindOf(item);
  if (!k) return null;
  const { label, d } = KIND_ICONS[k.kind];
  return (
    <li className={`whats-new-item whats-new-${k.kind}`}>
      <svg viewBox="0 0 12 12" width="14" height="14" fill="none" stroke="currentColor" strokeWidth="1.2" strokeLinecap="round" strokeLinejoin="round" role="img" aria-label={label}>
        <title>{label}</title>
        <path d={d} />
      </svg>
      <span>{k.text}</span>
    </li>
  );
}

// Plain text from the release pages (see whats_new in update.rs), never rendered as HTML or Markdown.
function WhatsNewList({ notes }: { notes: ReleaseNotes[] }) {
  return (
    <div className="whats-new">
      {notes.map((n) => (
        <section key={n.version}>
          <h3>
            Version {n.version}
            <span className="whats-new-meta muted">
              {n.published && <> · {new Date(n.published).toLocaleDateString()}</>} ·{" "}
              <a href={`${REPO}/releases/tag/v${n.latest ?? n.version}`} onClick={openLink}>
                Release notes on GitHub
              </a>
            </span>
          </h3>
          <ul>
            {n.items.map((item, i) => <WhatsNewItem key={i} item={item} />)}
          </ul>
        </section>
      ))}
    </div>
  );
}

// One list: features, then bug fixes, then chores.
function KindList({ items }: { items: string[] }) {
  const c = byKind(items);
  return (
    <ul>
      {[...c.feature, ...c.bug, ...c.chore].map((item, i) => (
        <WhatsNewItem key={i} item={item} />
      ))}
    </ul>
  );
}

const releaseLink = (v: string, label = v) => (
  <a href={`${REPO}/releases/tag/v${v}`} onClick={openLink}>
    {label}
  </a>
);

// The About dialog's notes: one section per minor version, shown as X.Y.*, linked to its newest release, then the items of all its patches in one list.
function ReleaseColumns({ notes }: { notes: ReleaseNotes[] }) {
  return (
    <div className="whats-new">
      {notes.map((n) => {
        const label = `${n.version.split(".").slice(0, 2).join(".")}.*`;
        const newest = n.latest!; // ReleaseColumns only gets groups made by byMinor
        return (
          <section key={n.version} className="release-row" aria-label={`Version ${label}`}>
            <div className="release-versions">
              <span>{releaseLink(newest, label)}</span>
              {n.items.some(isBreaking) && (
                <a href={`${REPO}/releases/tag/v${newest}`} onClick={openLink}>
                  Breaking changes
                </a>
              )}
            </div>
            <KindList items={n.items} />
          </section>
        );
      })}
    </div>
  );
}

// Above the per-version list: the items of every version since the one running when the dialog was last opened, together.
function SinceSeen({ running, notes }: { running: string; notes: ReleaseNotes[] }) {
  const skipped = notes.map((n) => n.version).filter((v) => v !== running);
  return (
    <section className="whats-new" aria-labelledby="since-seen">
      <h3 id="since-seen">New since you last looked</h3>
      <div className="release-row">
        <div className="release-versions">
          <span>{releaseLink(running)}</span>
          {skipped.length > 0 && (
            <span className="muted">
              skipped{" "}
              {skipped.map((v, i) => (
                <span key={v}>
                  {i > 0 && ", "}
                  {releaseLink(v)}
                </span>
              ))}
            </span>
          )}
        </div>
        <KindList items={notes.flatMap((n) => n.items)} />
      </div>
    </section>
  );
}

type ReleaseHistory = { seen: string | null; notes: ReleaseNotes[] };

// The release history, fetched from GitHub once on mount (see history in update.rs), or why it could not be.
function useReleaseHistory() {
  const [history, setHistory] = useState<ReleaseHistory | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    invoke<ReleaseHistory>("release_history").then(setHistory, (e) => setError(String(e)));
  }, []);
  return { history, error };
}

// The releases with notes, split into those new since the version last seen and the rest, which leaves them out.
// rest is undefined until the history arrives.
function splitReleases(history: ReleaseHistory | null, running: string) {
  if (!history) return { since: [], rest: undefined };
  const shown = history.notes.filter((n) => n.items.length > 0);
  const since = sinceSeen(shown, history.seen, running);
  return { since, rest: shown.filter((n) => !since.some((s) => s.version === n.version)) };
}

// Opens dialog as a modal with focus on first, and gives focus back on close, as in SettingsForm.
function useModal(dialog: RefObject<HTMLDialogElement | null>, first: RefObject<HTMLElement | null>) {
  const [before] = useState(() => document.activeElement as HTMLElement | null);
  useEffect(() => {
    dialog.current?.showModal();
    // showModal() focuses the dialog's first control, which need not be the one wanted.
    first.current?.focus();
    return () => before?.focus();
  }, [before]);
}

// Restarting Harness, and why the last try failed.
function useRestart() {
  const [restarting, setRestarting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const restart = () => {
    setRestarting(true);
    setError(null);
    invoke("restart_app").catch(async (e) => {
      if (await detectMacGone("restart button")) return;
      setRestarting(false);
      setError(String(e));
    });
  };
  return { restarting, error, restart };
}

function ReleaseNotesBody({ error, notes }: { error: string | null; notes: ReleaseNotes[] | undefined }) {
  if (error) return <p className="error">Could not load the release notes: {error}</p>;
  if (!notes) return <p className="muted">Loading release notes…</p>;
  if (!notes.length) return <p className="muted">No release notes yet.</p>;
  return <ReleaseColumns notes={notes} />;
}

// Opened from the version line. The notes are fetched from GitHub each time it opens.
// Restart is off while an update is under way, which restarts by itself.
function AboutDialog({ version, updating, onClose }: { version: string; updating: boolean; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const close = useRef<HTMLButtonElement>(null);
  useModal(dialog, close);
  const { history, error } = useReleaseHistory();
  const { since, rest } = splitReleases(history, version);
  const { restarting, error: restartError, restart } = useRestart();
  return (
    <dialog ref={dialog} className="connect about" aria-labelledby="about-title" onClose={onClose}>
      <h2 id="about-title" className="about-title">
        Harness {version}
        <a className="about-github" href={REPO} aria-label="Harness on GitHub" title="Harness on GitHub" onClick={openLink}>
          <GitHubIcon />
        </a>
      </h2>
      <p className="muted about-tagline">Your projects and their Claude Code sessions in one window, on your Mac and your phone.</p>
      {since.length > 0 && <SinceSeen running={version} notes={since} />}
      <h3>Release notes</h3>
      <ReleaseNotesBody error={error} notes={rest && byMinor(rest)} />
      {restartError && <p className="error">Could not restart: {restartError}</p>}
      <div className="settings-row settings-actions">
        <button
          className="close"
          disabled={restarting || updating}
          aria-label={isRemote ? "Restart Harness on your Mac" : "Restart Harness"}
          onClick={restart}
        >
          {restarting ? "Restarting…" : "Restart"}
        </button>
        <button ref={close} className="close" data-primary onClick={() => dialog.current?.close()}>
          Close
        </button>
      </div>
    </dialog>
  );
}

// While open, Escape anywhere or a press outside box closes it; also while only hovered, when focus is elsewhere.
export function useCloseOnEscapeOrOutside(open: boolean, box: RefObject<HTMLElement | null>, setOpen: (open: boolean) => void) {
  useEffect(() => {
    if (!open) return;
    const escape = (e: globalThis.KeyboardEvent) => e.key === "Escape" && setOpen(false);
    const outside = (e: PointerEvent) => box.current?.contains(e.target as Node) || setOpen(false);
    document.addEventListener("keydown", escape);
    document.addEventListener("pointerdown", outside);
    return () => (document.removeEventListener("keydown", escape), document.removeEventListener("pointerdown", outside));
  }, [open]);
}

// For a pointer handler that only a mouse triggers, since a phone has no hover.
const requireMouse = (act: () => void) => (e: { pointerType: string }) => e.pointerType === "mouse" && act();

// The notes popover's open state and the handlers on the box around the upgrade button that open and close it:
// hovering with a mouse, keyboard focus on the button, Escape, and focus leaving the box.
function useNotesPopover(hasNotes: boolean) {
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLSpanElement>(null);
  useCloseOnEscapeOrOutside(open, box, setOpen);
  const boxProps = {
    ref: box,
    onPointerEnter: requireMouse(() => setOpen(true)),
    onPointerLeave: requireMouse(() => setOpen(false)),
    onKeyDown: (e: KeyboardEvent) => {
      // Prevented, so the phone's sidebar drawer stays open (see closeNav).
      if (open && hasNotes && e.key === "Escape") (e.preventDefault(), setOpen(false));
    },
    onBlur: (e: FocusEvent) => box.current?.contains(e.relatedTarget as Node) || setOpen(false),
  };
  const openOnKeyboardFocus = (e: FocusEvent<HTMLButtonElement>) => e.currentTarget.matches(":focus-visible") && setOpen(true);
  return { open, toggle: () => setOpen((o) => !o), boxProps, openOnKeyboardFocus };
}

function captionUpgradeButton(state: string, busy: boolean, version: string) {
  if (state === "restarting") return "Restarting…";
  return busy ? "Downloading…" : `↑ ${version}`;
}

const nameUpgradeButton = (version: string) => `Update${isRemote ? " Harness on your Mac" : ""} to ${version} and restart`;

const fillProgress = (progress: number | null) => (progress === null ? undefined : ({ "--progress": `${progress * 100}%` } as CSSProperties));

// The upgrade button's notes, hidden until opened, and on a phone, which has no hover, a "?" button that toggles them.
function UpgradeNotes({ version, notes, open, toggle }: { version: string; notes: ReleaseNotes[]; open: boolean; toggle: () => void }) {
  return (
    <>
      {isRemote && (
        <button className="update-notes" aria-label={`What's new in ${version}`} aria-expanded={open} aria-controls="whats-new" onClick={toggle}>
          ?
        </button>
      )}
      {/* Always in the page, hidden while closed, so screen readers read it as the button's description.
          Focusable so a click or a scroll inside does not count as focus leaving. */}
      <div id="whats-new" className="whats-new-popover" role="region" aria-label={`What's new in ${version}`} tabIndex={-1} hidden={!open}>
        <WhatsNewList notes={notes} />
      </div>
    </>
  );
}

// Downloading and restarting are left to the user, who may be typing in a terminal.
// The sidebar's upgrade button, labelled with the new version number; a failure shows on the version line.
// notes, when given, show while the button is hovered or focused from the keyboard; a phone has no hover, so there a
// "?" beside it toggles them. Escape, a tap outside or focus leaving closes them.
// progress: the share of the download done, from 0 to 1; null when it is not known.
function RestartToUpdate({ version, state, notes, progress }: { version: string; state: string; notes: ReleaseNotes[]; progress: number | null }) {
  const [clicked, setClicked] = useState(false);
  const busy = clicked || state !== "available";
  const hasNotes = !busy && notes.length > 0;
  const { open, toggle, boxProps, openOnKeyboardFocus } = useNotesPopover(hasNotes);
  const upgrade = () => {
    setClicked(true);
    invoke("restart_to_update").catch(async () => {
      if (await detectMacGone("update button")) return;
      setClicked(false);
    });
  };
  return (
    <span {...boxProps}>
      <button
        className="update-restart"
        disabled={busy}
        style={fillProgress(progress)}
        aria-label={busy ? undefined : nameUpgradeButton(version)}
        aria-describedby={hasNotes ? "whats-new" : undefined}
        onFocus={openOnKeyboardFocus}
        onClick={upgrade}
      >
        {captionUpgradeButton(state, busy, version)}
      </button>
      {hasNotes && <UpgradeNotes version={version} notes={notes} open={open} toggle={toggle} />}
    </span>
  );
}

// A problem with the Mac, from health in main.rs; resets_at is when it clears by itself.
type Warning = { title: string; description: string; resets_at: number | null };

// undefined until the first answer; a string when the last check failed.
type Health = Warning[] | string | undefined;

function describeHealth(warnings: Health) {
  if (warnings === undefined) return "Status: checking";
  if (typeof warnings === "string") return "Status: could not be checked";
  const n = warnings.length;
  return n ? `Status: ${n} warning${n === 1 ? "" : "s"}` : "Status: all good";
}

function pickOrbClass(warnings: Health) {
  if (!Array.isArray(warnings)) return "orb unknown";
  return warnings.length ? "orb warning" : "orb";
}

// The orb beside the version: green with no warnings, flashing red with some, grey when the Mac could not be asked
// (the phone has lost it). A click lists the warnings.
function StatusOrb() {
  const [warnings, setWarnings] = useState<Health>();
  const [open, setOpen] = useState(false);
  usePoll<Warning[]>("health", 30_000, setWarnings, (e) => setWarnings(String(e)));
  const n = Array.isArray(warnings) ? warnings.length : 0;
  const label = describeHealth(warnings);
  return (
    <>
      <button className="status-open" aria-label={label} title={label} onClick={() => setOpen(true)}>
        <span className={pickOrbClass(warnings)} />
        {n > 0 && <span aria-hidden="true">{n}</span>}
      </button>
      {open && <StatusDialog warnings={warnings} onClose={() => setOpen(false)} />}
    </>
  );
}

function StatusDialog({ warnings, onClose }: { warnings: Health; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  // Focus goes back here on close, as in SettingsForm.
  const [before] = useState(() => document.activeElement as HTMLElement | null);
  useEffect(() => {
    dialog.current?.showModal();
    return () => before?.focus();
  }, [before]);
  const when = (secs: number) => new Date(secs * 1000).toLocaleString([], { weekday: "long", hour: "2-digit", minute: "2-digit" });
  return (
    <dialog ref={dialog} className="connect" aria-labelledby="status-title" onClose={onClose}>
      <h2 id="status-title">Status</h2>
      {typeof warnings === "string" ? (
        <p className="error">Could not check the Mac: {warnings}</p>
      ) : warnings === undefined ? (
        <p className="muted">Checking…</p>
      ) : warnings.length === 0 ? (
        <p>Everything is fine: no problems found.</p>
      ) : (
        warnings.map((w) => (
          <section key={w.title}>
            <h3>{w.title}</h3>
            <p>
              {w.description}
              {w.resets_at ? ` It resets ${when(w.resets_at)}.` : null}
            </p>
          </section>
        ))
      )}
      <div className="settings-row settings-actions">
        <button className="close" data-primary onClick={() => dialog.current?.close()}>
          Close
        </button>
      </div>
    </dialog>
  );
}

// One Claude account's limits, from account_usage in main.rs: [percent used, reset time] for the five-hour window,
// then the weekly one; null when not reported yet or already reset.
// active: the account Automatic starts new sessions on now.
type AccountUsage = { account: string; windows: [[number, number] | null, [number, number] | null]; active: boolean };

// "7pm", or "7:30pm" off the hour.
const hourText = (d: Date) =>
  `${d.getHours() % 12 || 12}${d.getMinutes() ? `:${String(d.getMinutes()).padStart(2, "0")}` : ""}${d.getHours() < 12 ? "am" : "pm"}`;
// "4th".
const dayText = (n: number) => `${n}${[11, 12, 13].includes(n % 100) ? "th" : ["th", "st", "nd", "rd"][n % 10] ?? "th"}`;

// Above the version line: one row per Claude account with its five-hour and weekly usage, when each resets, and a 2px
// bar per figure.
function AccountUsageRows() {
  const [rows, setRows] = useState<AccountUsage[]>([]);
  useEffect(() => {
    const load = () => document.hidden || poll<AccountUsage[]>("account_usage").then(setRows, () => {});
    load();
    const timer = setInterval(load, 30_000);
    return () => clearInterval(timer);
  }, []);
  if (!rows.length) return null;
  const cell = (w: [number, number] | null, weekly: boolean, label: string) => {
    if (!w) return <div className="account-usage-cell" role="group" aria-label={`${label}: no figures yet`}>–</div>;
    const [used, resets] = w;
    const d = new Date(resets * 1000);
    const when = weekly ? `${dayText(d.getDate())} ${hourText(d)}` : hourText(d);
    const pct = Math.min(100, Math.round(used));
    return (
      <div className="account-usage-cell" role="group" aria-label={`${label}: ${pct}% used, resets ${when}`}>
        {when}
        <div className="account-usage-bar">
          <span style={{ width: `${pct}%` }} />
        </div>
      </div>
    );
  };
  return (
    <div className="muted account-usage" title="Claude usage: the five-hour limit, then the weekly limit, and when each resets">
      {rows.map((r) => {
        const name = r.account === "@main" ? "Main" : r.account;
        return (
          <div key={r.account} className="account-usage-row">
            <span aria-hidden="true">{r.active ? "→" : ""}</span>
            <span className="account-usage-name">
              {name}
              {r.active && <span className="sr-only">, new sessions start here</span>}
            </span>
            {cell(r.windows[0], false, `${name}, five-hour limit`)}
            {cell(r.windows[1], true, `${name}, weekly limit`)}
          </div>
        );
      })}
    </div>
  );
}

type UpdateStatus = UpdateReport["status"];

// What the version line reads out about the update check.
function describeUpdate(s: UpdateStatus) {
  switch (s.state) {
    case "up_to_date":
      return "Up to date";
    case "updating":
      return `Downloading ${s.version}…`;
    case "restarting":
      return `Restarting into ${s.version}…`;
    case "available":
      return `Version ${s.version} is available${isRemote ? " for your Mac" : ""}`;
    default:
      return "";
  }
}

// The share of the download done, from 0 to 1; null when not downloading or GitHub does not list the size.
function measureDownload(s: UpdateStatus) {
  return s.state === "updating" && s.size ? Math.min(s.downloaded / s.size, 1) : null;
}

// The update's state for screen readers alone, or a failed upgrade's reason or why it waits, which show.
function UpdateStatusLine({ status }: { status: UpdateStatus }) {
  const failure = status.state === "available" && status.failed ? `Could not update: ${status.failed}` : null;
  const waiting = status.state === "available" ? status.waiting : null;
  const className = failure ? "update-failed" : waiting ? "update-waiting" : "sr-only";
  return (
    <span role="status" className={className}>
      {failure ?? waiting ?? describeUpdate(status)}
    </span>
  );
}

// The upgrade button, once a newer version is found. A newer one replaces it, starting afresh.
function UpgradeButton({ status }: { status: UpdateStatus }) {
  if (!("version" in status)) return null;
  return (
    <RestartToUpdate
      key={status.version}
      version={status.version}
      state={status.state}
      notes={status.state === "available" ? status.notes : []}
      progress={measureDownload(status)}
    />
  );
}

// The sidebar's version line, which follows the update check (see update.rs), with an upgrade button once a newer
// version is found; checks go on after that, and a newer one replaces it. Nothing is downloaded before a click.
function Updates() {
  const [report, setReport] = useState<UpdateReport | null>(null);
  const [about, setAbout] = useState(false);
  // Often enough to follow a check and an update as they happen; update_status only reads a lock.
  // Faster while downloading, so the upgrade button's fill moves smoothly.
  usePoll<UpdateReport>("update_status", report?.status.state === "updating" ? 500 : 2000, setReport, () => {});
  if (!report?.status) return null;
  const s = report.status;
  const busy = s.state === "updating" || s.state === "restarting";
  return (
    <div className="muted version" aria-busy={busy}>
      <StatusOrb />
      <button className={`about-open${busy ? " busy" : ""}`} aria-label={`About Harness ${report.version}`} onClick={() => setAbout(true)}>
        Harness {report.version}
      </button>
      {about && <AboutDialog version={report.version} updating={busy} onClose={() => setAbout(false)} />}
      <UpgradeButton status={s} />
      <UpdateStatusLine status={s} />
    </div>
  );
}

export { AccountUsageRows, Updates };
