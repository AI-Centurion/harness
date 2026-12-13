import { useEffect, useRef, useState, type CSSProperties, type MouseEvent } from "react";
import { checkConnection, connection, invoke, isRemote, poll } from "./transport";
import { GitHubIcon } from "./icons";

type UpdateReport = {
  // The running version.
  version: string;
  status:
    | { state: "unchecked" | "up_to_date" | "dev" }
    // Not downloaded yet. notes: what is new in each version after the running one, newest first; empty when the
    // releases say nothing. failed: why the last click could not finish.
    | { state: "available"; version: string; notes: ReleaseNotes[]; failed: string | null }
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
            {n.items.map((item, i) => kindOf(item)?.kind !== "chore" && <WhatsNewItem key={i} item={item} />)}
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

const releaseLink = (v: string) => (
  <a href={`${REPO}/releases/tag/v${v}`} onClick={openLink}>
    {v}
  </a>
);

// The About dialog's notes: one section per version, with a link to it, then its items in one list.
function ReleaseColumns({ notes }: { notes: ReleaseNotes[] }) {
  return (
    <div className="whats-new">
      {notes.map((n) => (
        <section key={n.version} className="release-row" aria-label={`Version ${n.version}`}>
          <div className="release-versions">
            <span>{releaseLink(n.version)}</span>
            {n.items.some(isBreaking) && (
              <a href={`${REPO}/releases/tag/v${n.version}`} onClick={openLink}>
                Breaking changes
              </a>
            )}
          </div>
          <KindList items={n.items} />
        </section>
      ))}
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

// Opened from the version line. The notes are fetched from GitHub each time it opens (see history in update.rs).
// Restart is off while an update is under way, which restarts by itself.
function AboutDialog({ version, updating, onClose }: { version: string; updating: boolean; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const close = useRef<HTMLButtonElement>(null);
  const [history, setHistory] = useState<{ seen: string | null; notes: ReleaseNotes[] } | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [restarting, setRestarting] = useState(false);
  const [restartError, setRestartError] = useState<string | null>(null);
  // Focus goes back here on close, as in SettingsForm.
  const [before] = useState(() => document.activeElement as HTMLElement | null);
  useEffect(() => {
    dialog.current?.showModal();
    // showModal() focuses the first control, the GitHub link.
    close.current?.focus();
    invoke<{ seen: string | null; notes: ReleaseNotes[] }>("release_history").then(setHistory, (e) => setError(String(e)));
    return () => before?.focus();
  }, [before]);
  const shown = history?.notes.filter((n) => n.items.length > 0);
  const since = history && shown ? sinceSeen(shown, history.seen, version) : [];
  // The versions in the section above are left out of the list below.
  const rest = shown?.filter((n) => !since.some((s) => s.version === n.version));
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
      {error ? (
        <p className="error">Could not load the release notes: {error}</p>
      ) : rest?.length ? (
        <ReleaseColumns notes={rest} />
      ) : shown ? (
        <p className="muted">No release notes yet.</p>
      ) : (
        <p className="muted">Loading release notes…</p>
      )}
      {restartError && <p className="error">Could not restart: {restartError}</p>}
      <div className="settings-row settings-actions">
        <button
          className="close"
          disabled={restarting || updating}
          aria-label={isRemote ? "Restart Harness on your Mac" : "Restart Harness"}
          onClick={() => {
            setRestarting(true);
            setRestartError(null);
            invoke("restart_app").catch(async (e) => {
              // From the phone, the Mac quitting can cut off its answer: the "Can't connect" screen covers that.
              if (isRemote && (await checkConnection("restart button"), !connection.reachable())) return;
              setRestarting(false);
              setRestartError(String(e));
            });
          }}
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

// Downloading and restarting are left to the user, who may be typing in a terminal.
// The sidebar's upgrade button, labelled with the new version number; a failure shows on the version line.
// notes, when given, show while the button is hovered or focused from the keyboard; a phone has no hover, so there a
// "?" beside it toggles them. Escape, a tap outside or focus leaving closes them.
// progress: the share of the download done, from 0 to 1; null when it is not known.
function RestartToUpdate({ version, state, notes, progress }: { version: string; state: string; notes: ReleaseNotes[]; progress: number | null }) {
  const [clicked, setClicked] = useState(false);
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLSpanElement>(null);
  const busy = clicked || state !== "available";
  const hasNotes = !busy && notes.length > 0;
  useEffect(() => {
    if (!open) return;
    // Also while only hovered, when focus is elsewhere.
    const escape = (e: globalThis.KeyboardEvent) => e.key === "Escape" && setOpen(false);
    const outside = (e: PointerEvent) => box.current?.contains(e.target as Node) || setOpen(false);
    document.addEventListener("keydown", escape);
    document.addEventListener("pointerdown", outside);
    return () => (document.removeEventListener("keydown", escape), document.removeEventListener("pointerdown", outside));
  }, [open]);
  return (
    <span
      ref={box}
      onPointerEnter={(e) => e.pointerType === "mouse" && setOpen(true)}
      onPointerLeave={(e) => e.pointerType === "mouse" && setOpen(false)}
      onKeyDown={(e) => {
        // Prevented, so the phone's sidebar drawer stays open (see closeNav).
        if (open && hasNotes && e.key === "Escape") (e.preventDefault(), setOpen(false));
      }}
      onBlur={(e) => box.current?.contains(e.relatedTarget as Node) || setOpen(false)}
    >
      <button
        className="update-restart"
        disabled={busy}
        style={progress === null ? undefined : ({ "--progress": `${progress * 100}%` } as CSSProperties)}
        aria-label={!busy ? `Update${isRemote ? " Harness on your Mac" : ""} to ${version} and restart` : undefined}
        aria-describedby={hasNotes ? "whats-new" : undefined}
        onFocus={(e) => e.currentTarget.matches(":focus-visible") && setOpen(true)}
        onClick={() => {
          setClicked(true);
          invoke("restart_to_update").catch(async () => {
            // From the phone, the Mac quitting can cut off its answer: the "Can't connect" screen covers that.
            if (isRemote && (await checkConnection("update button"), !connection.reachable())) return;
            setClicked(false);
          });
        }}
      >
        {state === "restarting" ? "Restarting…" : busy ? "Downloading…" : `↑ ${version}`}
      </button>
      {isRemote && hasNotes && (
        <button
          className="update-notes"
          aria-label={`What's new in ${version}`}
          aria-expanded={open}
          aria-controls="whats-new"
          onClick={() => setOpen((o) => !o)}
        >
          ?
        </button>
      )}
      {hasNotes && (
        // Always in the page, hidden while closed, so screen readers read it as the button's description.
        // Focusable so a click or a scroll inside does not count as focus leaving.
        <div id="whats-new" className="whats-new-popover" role="region" aria-label={`What's new in ${version}`} tabIndex={-1} hidden={!open}>
          <WhatsNewList notes={notes} />
        </div>
      )}
    </span>
  );
}

// A problem with the Mac, from health in main.rs; resets_at is when it clears by itself.
type Warning = { title: string; description: string; resets_at: number | null };

// The orb beside the version: green with no warnings, flashing red with some, grey when the Mac could not be asked
// (the phone has lost it). A click lists the warnings.
function StatusOrb() {
  // undefined until the first answer; a string when the last check failed.
  const [warnings, setWarnings] = useState<Warning[] | string>();
  const [open, setOpen] = useState(false);
  useEffect(() => {
    const load = () => document.hidden || poll<Warning[]>("health").then(setWarnings, (e) => setWarnings(String(e)));
    load();
    const timer = setInterval(load, 30_000);
    return () => clearInterval(timer);
  }, []);
  const n = Array.isArray(warnings) ? warnings.length : 0;
  const label = Array.isArray(warnings)
    ? n
      ? `Status: ${n} warning${n === 1 ? "" : "s"}`
      : "Status: all good"
    : warnings === undefined
      ? "Status: checking"
      : "Status: could not be checked";
  return (
    <>
      <button className="status-open" aria-label={label} title={label} onClick={() => setOpen(true)}>
        <span className={`orb${!Array.isArray(warnings) ? " unknown" : n ? " warning" : ""}`} />
        {n > 0 && <span aria-hidden="true">{n}</span>}
      </button>
      {open && <StatusDialog warnings={warnings} onClose={() => setOpen(false)} />}
    </>
  );
}

function StatusDialog({ warnings, onClose }: { warnings: Warning[] | string | undefined; onClose: () => void }) {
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

// The sidebar's version line, which follows the update check (see update.rs), with an upgrade button once a newer
// version is found; checks go on after that, and a newer one replaces it. Nothing is downloaded before a click.
function Updates() {
  const [report, setReport] = useState<UpdateReport | null>(null);
  const [about, setAbout] = useState(false);
  const downloading = report?.status.state === "updating";
  useEffect(() => {
    // Not while hidden, so a phone in a pocket does not wake its radio.
    const load = () => document.hidden || poll<UpdateReport>("update_status").then(setReport, () => {});
    load();
    // Often enough to follow a check and an update as they happen; update_status only reads a lock.
    // Faster while downloading, so the upgrade button's fill moves smoothly.
    const timer = setInterval(load, downloading ? 500 : 2000);
    return () => clearInterval(timer);
  }, [downloading]);
  const s = report?.status;
  if (!report || !s) return null;
  const busy = s.state === "updating" || s.state === "restarting";
  const reason = s.state === "available" ? s.failed : null;
  const failure = reason ? `Could not update: ${reason}` : null;
  // Shown only when it is a failure; otherwise read out by screen readers alone.
  const text =
    failure ??
    (s.state === "up_to_date"
      ? "Up to date"
      : s.state === "updating"
        ? `Downloading ${s.version}…`
        : s.state === "restarting"
          ? `Restarting into ${s.version}…`
          : s.state === "available"
            ? `Version ${s.version} is available${isRemote ? " for your Mac" : ""}`
            : "");
  return (
    <div className="muted version" aria-busy={busy}>
      <StatusOrb />
      <button className={`about-open${busy ? " busy" : ""}`} aria-label={`About Harness ${report.version}`} onClick={() => setAbout(true)}>
        Harness {report.version}
      </button>
      {about && <AboutDialog version={report.version} updating={busy} onClose={() => setAbout(false)} />}
      {(s.state === "available" || s.state === "updating" || s.state === "restarting") && (
        <>
          <RestartToUpdate
            key={s.version}
            version={s.version}
            state={s.state}
            notes={s.state === "available" ? s.notes : []}
            progress={s.state === "updating" && s.size ? Math.min(s.downloaded / s.size, 1) : null}
          />
        </>
      )}
      <span role="status" className={failure ? "update-failed" : "sr-only"}>
        {text}
      </span>
    </div>
  );
}

export { AccountUsageRows, Updates };
