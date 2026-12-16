import { useEffect, useRef, useState, type MouseEvent, type PointerEvent, type ReactNode, type RefObject } from "react";
import { invoke } from "./transport";
import { DictatedTextarea } from "./dictation";
import { type ArchivedItem, type ArchiveTarget, type FullLimits, hasWorker, itemTitle, MEMORY_SHORT, MODELS, type PandaMark, type Persona, plural, openLink, type Project, QUEUE_BREAKS, type QueueBusy, type QueueCall, type QueueItem, SadPanda, unreadKey, useDialogButton, useDraft, useSavedScroll, useVerdicts } from "./util";
import { MenuIcon, PauseIcon, PlayIcon } from "./icons";
import { useCloseOnEscapeOrOutside } from "./about";
import { AddImageButton, ImageField, useImages, ZoomImage } from "./images";
import { Markdown } from "./markdown";
import { useShowPane } from "./chat";
import type { ChatStarter } from "./diff";
import type { OpenArchived } from "./metrics";

// A small dot on the row that needs the user: red where something waits on them, pulsing red where an agent has
// stopped until they act (`label` says why), blue where something changed that they have not opened.
const DOT_LABELS = { asking: "Waiting for you", blocked: "Stopped until you act", ready: "Ready to merge", unread: "Unread" };
const Dot = ({ kind, label = DOT_LABELS[kind] }: { kind: keyof typeof DOT_LABELS; label?: string }) => (
  <span className={kind === "unread" || kind === "blocked" ? `dot ${kind}` : "dot"} role="img" aria-label={label} title={label} />
);

// The red dot of an agent's row: pulsing while it is blocked (`blocked`, its reason), steady while it only asks.
const AgentDot = ({ asking, blocked }: { asking: boolean; blocked?: string | null }) =>
  blocked ? <Dot kind="blocked" label={blocked} /> : asking ? <Dot kind="asking" /> : null;
const SIZES = ["paper cut", "small", "large", "x-large"];

// Whether a queue item shows its blue dot: 1 while it is proposed or in Clarify, 0 in every other state. An item turns
// blue when it becomes proposed or moves to Clarify; leaving those states drops the rank to 0, which is saved as seen,
// so a later return to Clarify turns it blue again.
const itemRank = (i: QueueItem) => (i.state === "proposed" || i.state === "clarify" ? 1 : 0);

// The 🤖 for Fable's work: an item a Fable conversation added, or a pull request the judge lets merge by itself.
function RobotHead({ title }: { title: string }) {
  return (
    <span className="robot-head" title={title} aria-label={title} role="img">
      🤖
    </span>
  );
}

// The 🔥 for an item the triager judged safe to merge without a person reading it, once deklonked and green.
function AutomergeFlame({ item }: { item: QueueItem }) {
  if (!item.automerge) return null;
  return (
    <span className="automerge" title={item.automerge_reason ?? "Safe to merge automatically after deklonk"} aria-label="Auto-mergeable" role="img">
      🔥
    </span>
  );
}

const CATEGORY_LABEL = { bug: "Bug", feature: "Feature", chore: "Chore" };

const QUEUE_LABEL: Record<QueueItem["state"], string> = {
  triaging: "Triaging",
  queued: "Queued",
  hold: "Changing",
  failed: "Triage failed",
  working: "Working",
  checks: "Checks running",
  review: "Waiting to merge",
  work_failed: "Work failed",
  stopped: "Stopped",
  talking: "Chat",
  proposed: "Proposed",
  clarify: "Questions for you",
};

const TALK_HINT = "A conversation with its own Claude, outside the queue, that answers your questions and, when you ask, edits files, runs commands, commits and opens pull requests. It is listed under Agents until you end it.";

// Adds an item at the bottom of a project's queue, where a triager then writes its brief; with talk, starts a
// chat instead.
// `subject` (with talk): what the chat is about, shown under the heading, as "#600 feat: pulse red…"; `draft` names where
// the unsent text and images are saved, one per subject.
function NewItemDialog({ project, name, talk, subject, draft, error, onAdd, onClose }: { project: string; name: string; talk?: boolean; subject?: string; draft?: string; error: string | null; onAdd: (text: string, images: string[], model?: string) => Promise<boolean>; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const box = useRef<HTMLTextAreaElement>(null);
  const key = draft ?? (talk ? "talk" : "item");
  const [text, setText] = useDraft(project, key);
  const [sending, setSending] = useState(false);
  // A conversation starts on Opus unless another model is picked.
  const [model, setModel] = useState("opus");
  const pictures = useImages(box, project, key);
  const canAdd = (!!text.trim() || pictures.ready) && !pictures.uploading && !sending;
  useEffect(() => dialog.current?.showModal(), []);

  async function add() {
    if (!canAdd) return;
    setSending(true);
    if (await onAdd(text.trim(), pictures.images.flatMap((i) => (i.path ? [i.path] : [])), talk ? model : undefined)) (setText(""), pictures.clear(), dialog.current?.close());
    else setSending(false);
  }

  return (
    <dialog
      ref={dialog}
      className="connect settings request ask new-item"
      aria-labelledby="new-item-title"
      onClose={(e) => e.target === e.currentTarget && onClose()}
    >
      <h2 id="new-item-title">{talk ? "New chat" : "New item"} for {name}</h2>
      {subject && <p className="chat-subject">{subject}</p>}
      <p className="muted">{talk ? `${TALK_HINT} It works in ${name}.` : `Added to the bottom of the queue of ${name}. Harness then reads a little of the code and writes a ticket for it.`}</p>
      <ImageField state={pictures} disabled={sending} />
      <DictatedTextarea
        box={box}
        aria-labelledby="new-item-title"
        placeholder={talk ? "What do you want to ask, or get done?" : "What should be done?"}
        value={text}
        readOnly={sending}
        autoFocus
        onValue={setText}
        onPaste={pictures.onPaste}
      />
      <div className="add-image-row">
        <AddImageButton state={pictures} disabled={sending} />
        {talk && (
          <div className="model-toggle" role="radiogroup" aria-label="Model">
            {MODELS.map((m) => (
              <button key={m} type="button" role="radio" aria-checked={model === m} disabled={sending} onClick={() => setModel(m)}>
                {m[0].toUpperCase() + m.slice(1)}
              </button>
            ))}
          </div>
        )}
      </div>
      {error && !sending && (
        <p className="error" role="alert">
          Not added: {error} Your text is kept.
        </p>
      )}
      <div className="settings-row settings-actions">
        <button className="close" onClick={() => dialog.current?.close()}>
          Cancel
        </button>
        <button className="close" disabled={!canAdd} data-primary onClick={add}>
          {sending ? (talk ? "Starting…" : "Adding…") : pictures.uploading ? "Uploading…" : talk ? "Start" : "Add"}
        </button>
      </div>
    </dialog>
  );
}

// Confirms deleting a queue item. Cancel comes first, so Enter on opening does not delete.
function DeleteItemDialog({ item, error, onDelete, onClose }: { item: QueueItem; error: string | null; onDelete: () => Promise<boolean>; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [deleting, setDeleting] = useState(false);
  useEffect(() => dialog.current?.showModal(), []);
  return (
    <dialog ref={dialog} className="connect" aria-labelledby="delete-item-title" onClose={onClose} onCancel={(e) => deleting && e.preventDefault()}>
      <h2 id="delete-item-title">Delete “{itemTitle(item)}”?</h2>
      <p>This removes the item and its ticket from the queue and cannot be undone.</p>
      {error && !deleting && <p className="error">{error}</p>}
      <div className="settings-row settings-actions">
        <button type="button" className="close" disabled={deleting} onClick={() => dialog.current?.close()}>
          Cancel
        </button>
        <button
          type="button"
          className="close"
          disabled={deleting}
          data-primary
          onClick={async () => {
            setDeleting(true);
            if (await onDelete()) dialog.current?.close();
            else setDeleting(false);
          }}
        >
          {deleting ? "Deleting…" : "Delete item"}
        </button>
      </div>
    </dialog>
  );
}

// What archiving the item does: its agent, if it has one, is closed, its working tree is freed, and its pull request,
// if it has one, stays open or is closed.
function describeArchive(item: QueueItem) {
  const agent = hasWorker(item) || item.state === "talking" ? "Its agent is closed. " : "";
  const pr = item.pr_number ? ` Pull request #${item.pr_number} can stay open or be closed on GitHub.` : "";
  return `${agent}It leaves the queue and its working tree goes back to the pool.${pr}`;
}

// Archive item, or for an item with a pull request, a choice between closing it and keeping it open.
function ArchiveButtons({ pr, archiving, archive }: { pr: number | null; archiving: boolean; archive: (closePr: boolean) => void }) {
  return (
    <>
      {pr ? (
        <button type="button" className="close" disabled={archiving} onClick={() => archive(true)}>
          Archive and close #{pr}
        </button>
      ) : null}
      <button type="button" className="close" disabled={archiving} data-primary onClick={() => archive(false)}>
        {archiving ? "Archiving…" : pr ? `Archive, keep #${pr} open` : "Archive item"}
      </button>
    </>
  );
}

// Confirms archiving a queue item in any state. One with a pull request asks whether to close it too. Cancel comes first,
// so Enter on opening does not archive.
function ArchiveItemDialog({ item, error, onArchive, onClose }: { item: QueueItem; error: string | null; onArchive: (closePr: boolean) => Promise<boolean>; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [archiving, setArchiving] = useState(false);
  useEffect(() => dialog.current?.showModal(), []);
  const archive = async (closePr: boolean) => {
    setArchiving(true);
    if (await onArchive(closePr)) dialog.current?.close();
    else setArchiving(false);
  };
  return (
    <dialog ref={dialog} className="connect" aria-labelledby="archive-item-title" onClose={onClose} onCancel={(e) => archiving && e.preventDefault()}>
      <h2 id="archive-item-title">Archive “{itemTitle(item)}”?</h2>
      <p>{describeArchive(item)}</p>
      {error && !archiving && <p className="error">{error}</p>}
      <div className="settings-row settings-actions">
        <button type="button" className="close" disabled={archiving} onClick={() => dialog.current?.close()}>
          Cancel
        </button>
        <ArchiveButtons pr={item.pr_number} archiving={archiving} archive={archive} />
      </div>
    </dialog>
  );
}

// The item's persona as a menu: No persona, the personas there are, and the item's own when it is not among them.
function PersonaMenu({ item, personas, disabled, onPick }: { item: QueueItem; personas: Persona[] | null; disabled: boolean; onPick: (persona: string) => void }) {
  return (
    <select className="queue-badge" aria-label="Persona" disabled={disabled} value={item.persona ?? ""} onChange={(e) => onPick(e.target.value)}>
      <option value="">No persona</option>
      {(personas ?? []).map((p) => (
        <option key={p.name} value={p.name}>
          {p.name}
        </option>
      ))}
      {item.persona && !personas?.some((p) => p.name === item.persona) && <option value={item.persona}>{item.persona}</option>}
    </select>
  );
}

// An item's model, persona and size, each a menu that changes it in place, and `children` after them. `busy`: a
// command runs on the item, so the menus are disabled.
function ItemBadges({ item, personas, call, busy, children }: { item: QueueItem; personas: Persona[] | null; call: QueueCall; busy: boolean; children?: ReactNode }) {
  const set = (field: string, value: string) => call("set_queue_item", { id: item.id, field, value });
  return (
    <span className="queue-badges">
      <select className="queue-badge model" aria-label="Model" disabled={busy} title={item.model_reason ?? "Model"} value={item.model ?? ""} onChange={(e) => set("model", e.target.value)}>
        {!item.model && <option value="">No model</option>}
        {MODELS.map((m) => (
          <option key={m} value={m}>
            {m}
          </option>
        ))}
      </select>
      <PersonaMenu item={item} personas={personas} disabled={busy} onPick={(persona) => set("persona", persona)} />
      {item.size && (
        <select className="queue-badge" aria-label="Size" disabled={busy} value={item.size} onChange={(e) => set("size", e.target.value)}>
          {SIZES.map((s) => (
            <option key={s} value={s}>
              {s}
            </option>
          ))}
        </select>
      )}
      {children}
    </span>
  );
}

// A checks item's pull request: opens in Harness when its folder, or another folder that is a checkout of its
// repository, is on this Mac, else in the browser.
function QueuePrLink({ item, onPr }: { item: QueueItem; onPr: (number: number, cwd: string) => void }) {
  return (
    <a
      className="queue-pr"
      href={item.pr_url ?? undefined}
      onClick={(e) => {
        e.preventDefault();
        if (item.pr_folder) onPr(item.pr_number!, item.pr_folder);
        else if (item.pr_url) openLink(item.pr_url, e.metaKey);
      }}
    >
      Pull request #{item.pr_number}
    </a>
  );
}

// An item that asks the user something: its agent asks, or the triager has questions.
const asksUser = (item: QueueItem) => item.agent_asking || item.state === "clarify";

// The orbs left of a card's border: red where it waits on the user, blue where it is unread. A card with neither has no
// gutter, so it sits further left.
function ItemOrbs({ item, unread }: { item: QueueItem; unread: Set<string> }) {
  if (!hasOrb(item, unread)) return null;
  return (
    <span className="gutter">
      <AgentDot asking={asksUser(item)} blocked={item.agent_blocked} />
      {unread.has(unreadKey.item(item.id)) && <Dot kind="unread" />}
    </span>
  );
}

const hasOrb = (item: QueueItem, unread: Set<string>) =>
  asksUser(item) || !!item.agent_blocked || unread.has(unreadKey.item(item.id));

const stateLabel = (item: QueueItem) => (item.starting ? "Starting" : QUEUE_LABEL[item.state]);

// A row's number, state and kinds, and what its triager is doing.
function ItemStateLine({ item }: { item: QueueItem }) {
  const triaging = item.state === "triaging";
  return (
    <div className="queue-state">
      T{item.id}{" "}
      {(triaging || item.starting) && <span className="spinner" aria-hidden="true" />}
      {stateLabel(item)}
      {triaging && item.step && <span className="queue-step">: {item.step}</span>}
      {item.category && <span className={`queue-kind kind-${item.category}`}>{CATEGORY_LABEL[item.category]}</span>}
      {item.overnight && <span className="queue-kind kind-overnight">Overnight</span>}
      {item.paused && <span className="queue-kind kind-paused">Paused</span>}
    </div>
  );
}

// The item being dragged and where it would land: before the row `before`, or at the bottom of section `to`.
type QueueDrag = { id: number; before: number | null; to: string };

function pauseClass(item: QueueItem) {
  return item.paused ? "paused" : "";
}

function dragClass(id: number, drag: QueueDrag | null) {
  if (drag?.id === id) return "dragging";
  return drag?.before === id ? "drop" : "";
}

function rowClass(item: QueueItem, movable: boolean, drag: QueueDrag | null, open: number | null, orb: boolean) {
  return [orb && "has-orb", "queue-item", item.state, item.model === "fable" && "fable", pauseClass(item), movable && "movable", dragClass(item.id, drag), open === item.id && "open"].filter(Boolean).join(" ");
}

function tileTitle(item: QueueItem, unread: Set<string>) {
  const kind = item.category && CATEGORY_LABEL[item.category];
  return [`T${item.id}`, item.agent_blocked || (asksUser(item) && DOT_LABELS.asking), unread.has(unreadKey.item(item.id)) && "Unread", QUEUE_LABEL[item.state], kind, item.model, item.persona, item.size].filter(Boolean).join(", ");
}

// An item's pull request: in Harness when its folder, or another folder that is a checkout of its repository, is on
// this Mac, else in the browser.
function openItemPr(item: QueueItem, onPr: (number: number, cwd: string) => void) {
  if (item.pr_folder) onPr(item.pr_number!, item.pr_folder);
  else if (item.pr_url) openLink(item.pr_url);
}

type CardTarget = "brief" | "agent" | "pr";

// What a click on the card opens: an item whose agent asks the user or works opens that agent, or the conversation
// that asks the triager's questions; an item whose work is done opens its pull request; any other item opens its brief.
function cardTarget(item: QueueItem): CardTarget {
  if (item.state === "clarify" || item.state === "working") return "agent";
  if (item.state === "checks" || item.state === "review") return item.pr_number ? "pr" : item.state === "checks" ? "agent" : "brief";
  return "brief";
}

function showItem(item: QueueItem, env: RowContext) {
  const target = cardTarget(item);
  if (target === "pr") openItemPr(item, env.onPr);
  else if (target === "brief") env.onOpen(item.id, true);
  else env.onOpen(item.id);
}

const TARGET_HINT: Record<CardTarget, string> = { brief: "Show the ticket", agent: "Show the agent", pr: "Show the pull request" };

function showItemHint(item: QueueItem) {
  if (item.state === "clarify") return "Show the conversation";
  return TARGET_HINT[cardTarget(item)];
}

// The running items a queued item waits for, as pick-up decides it (queue.rs `to_start`): their briefs change the
// same part of a file. The back end works this out each time the list is read. Empty when nothing blocks it.
function blockerText(item: QueueItem, items: QueueItem[]) {
  if (item.state !== "queued") return "";
  const by = items.filter((b) => item.overlaps.includes(b.id) && b.state === "working");
  return by.length ? `Waiting for ${by.map((b) => `${b.id}: ${itemTitle(b)}`).join("; ")}` : "";
}

// Only Fable conversations get `harness queue cleanup`, the one way an item gets added_by.
function fableReason(item: QueueItem, verdicts: Verdict[]) {
  const verdict = verdicts.find((v) => v.yes && v.number === item.pr_number && v.folder === item.pr_folder);
  return [item.added_by && "Added by Fable", verdict && `Would merge by itself: ${verdict.reason}`].filter(Boolean).join(". ");
}

type Verdict = ReturnType<typeof useVerdicts>[number];

// What every row of the queue needs from the column.
type RowContext = {
  items: QueueItem[];
  phone: boolean;
  grid: boolean;
  open: number | null;
  drag: QueueDrag | null;
  unread: Set<string>;
  personas: Persona[] | null;
  verdicts: Verdict[];
  call: QueueCall;
  busy: QueueBusy;
  onOpen: (id: number, brief?: boolean) => void;
  onDelete: (item: QueueItem) => void;
  onPr: (number: number, cwd: string) => void;
};

const ICON = { width: 12, height: 12, viewBox: "0 0 16 16", fill: "currentColor", "aria-hidden": true, className: "queue-brief-icon" } as const;

const LINK_ICONS: Record<CardTarget, ReactNode> = {
  brief: (
    <svg {...ICON}>
      <path d="M3 1.75C3 .784 3.784 0 4.75 0h4.586c.464 0 .909.184 1.237.513l2.914 2.914c.329.328.513.773.513 1.237v9.586A1.75 1.75 0 0 1 12.25 16h-7.5A1.75 1.75 0 0 1 3 14.25Zm1.75-.25a.25.25 0 0 0-.25.25v12.5c0 .138.112.25.25.25h7.5a.25.25 0 0 0 .25-.25V6h-2.75A1.75 1.75 0 0 1 8 4.25V1.5Zm6.75.062V4.25c0 .138.112.25.25.25h2.688l-.011-.013-2.914-2.914-.013-.011Z" />
    </svg>
  ),
  agent: (
    <svg {...ICON}>
      <path d="M8 0a.75.75 0 0 1 .75.75V3h3.5c1.243 0 2.25 1.007 2.25 2.25v.25h.25a.75.75 0 0 1 0 1.5H14.5v3.25A2.25 2.25 0 0 1 12.25 12.5h-8.5A2.25 2.25 0 0 1 1.5 10.25V7H1.25a.75.75 0 0 1 0-1.5H1.5v-.25C1.5 4.007 2.507 3 3.75 3h3.5V.75A.75.75 0 0 1 8 0ZM3.75 4.5a.75.75 0 0 0-.75.75v5c0 .414.336.75.75.75h8.5a.75.75 0 0 0 .75-.75v-5a.75.75 0 0 0-.75-.75ZM5.5 6.25a1 1 0 1 1 0 2 1 1 0 0 1 0-2Zm5 0a1 1 0 1 1 0 2 1 1 0 0 1 0-2ZM5 14.5h6a.75.75 0 0 1 0 1.5H5a.75.75 0 0 1 0-1.5Z" />
    </svg>
  ),
  pr: (
    <svg {...ICON}>
      <path d="M1.5 3.25a2.25 2.25 0 1 1 3 2.122v5.256a2.251 2.251 0 1 1-1.5 0V5.372A2.25 2.25 0 0 1 1.5 3.25Zm5.677-.177L9.573.677A.25.25 0 0 1 10 .854V2.5h1A2.5 2.5 0 0 1 13.5 5v5.628a2.251 2.251 0 1 1-1.5 0V5a1 1 0 0 0-1-1h-1v1.646a.25.25 0 0 1-.427.177L7.177 3.427a.25.25 0 0 1 0-.354ZM3.75 2.5a.75.75 0 1 0 0 1.5.75.75 0 0 0 0-1.5Zm0 9.5a.75.75 0 1 0 0 1.5.75.75 0 0 0 0-1.5Zm8.25.75a.75.75 0 1 0 1.5 0 .75.75 0 0 0-1.5 0Z" />
    </svg>
  ),
};

// An item's brief, agent and pull request, stacked in this order down the right edge of its card. One it has none of is disabled; the one a click on
// the card opens carries a green orb.
function ItemLinks({ item, env }: { item: QueueItem; env: RowContext }) {
  const target = cardTarget(item);
  const links: { key: CardTarget; label: string; enabled: boolean; open: () => void }[] = [
    { key: "brief", label: "Ticket", enabled: item.state !== "triaging" && item.state !== "failed", open: () => env.onOpen(item.id, true) },
    { key: "agent", label: "Agent", enabled: hasWorker(item) || item.state === "clarify", open: () => env.onOpen(item.id) },
    { key: "pr", label: item.pr_number ? `PR #${item.pr_number}` : "PR", enabled: !!item.pr_number, open: () => openItemPr(item, env.onPr) },
  ];
  return (
    <span className="queue-badges queue-links">
      {links.map(({ key, label, enabled, open }) => (
        <button
          key={key}
          className="queue-brief"
          disabled={!enabled}
          data-target={key === target || undefined}
          aria-current={key === target || undefined}
          onClick={(e) => {
            e.stopPropagation();
            open();
          }}
        >
          <span className={key === target ? "link-orb" : "link-orb spare"} title={key === target ? "Opens when you click the item" : undefined} />
          {LINK_ICONS[key]}
          {label}
        </button>
      ))}
    </span>
  );
}

// The model, persona and size of an item whose worker runs.
function WorkerMeta({ item, env, state }: { item: QueueItem; env: RowContext; state: ReactNode }) {
  return (
    <div className="queue-meta">
      <span className="queue-lead">
        {state}
        <span className="queue-badges">
          {[item.model, item.persona, item.size].filter(Boolean).map((t) => (
            <span key={t} className={t === item.model ? "queue-badge model" : "queue-badge"}>
              {t}
            </span>
          ))}
        </span>
      </span>
    </div>
  );
}

// The menus of an item waiting for a worker, and what it waits for.
function WaitingMeta({ item, env, state }: { item: QueueItem; env: RowContext; state: ReactNode }) {
  const blocked = blockerText(item, env.items);
  return (
    <div className="queue-meta">
      <span className="queue-lead">
        {state}
        <ItemBadges item={item} personas={env.personas} call={env.call} busy={env.busy.items.has(item.id)}>
          {blocked && (
            <span className="queue-blocked" title={blocked} aria-label={blocked} role="img">
              ⏳
            </span>
          )}
        </ItemBadges>
      </span>
    </div>
  );
}

// The states, besides queued and held, that an item waits in under Overnight with no worker: marked overnight after it
// stopped or failed, its triage failed, or a worker proposed it.
const OVERNIGHT_WAITING: QueueItem["state"][] = ["stopped", "work_failed", "failed", "proposed"];

// Whether an item's model, persona and size can be changed: it waits for a worker, in Next or in Overnight.
const hasMenus = (item: QueueItem) =>
  item.state === "queued" || item.state === "hold" || (item.overnight && OVERNIGHT_WAITING.includes(item.state));

function RowMeta({ item, env }: { item: QueueItem; env: RowContext }) {
  const state = <ItemStateLine item={item} />;
  if (hasWorker(item)) return <WorkerMeta item={item} env={env} state={state} />;
  if (hasMenus(item)) return <WaitingMeta item={item} env={env} state={state} />;
  return (
    <div className="queue-meta">
      <span className="queue-lead">{state}</span>
    </div>
  );
}

function RetryOrDelete({ error, busy, onRetry, onDelete }: { error: string | null; busy: boolean; onRetry: () => void; onDelete: () => void }) {
  return (
    <>
      {error && <p className="error">{error}</p>}
      <div className="queue-actions">
        <button disabled={busy} onClick={onRetry}>Retry</button>
        <button disabled={busy} onClick={onDelete}>Delete</button>
      </div>
    </>
  );
}

// What can be done with an item that stopped: a failed triage or failed or stopped work, retried or deleted; a
// proposed item, added or discarded.
function RowActions({ item, env }: { item: QueueItem; env: RowContext }) {
  const { call, onDelete } = env;
  const busy = env.busy.items.has(item.id);
  if (item.state === "failed") return <RetryOrDelete error={item.error} busy={busy} onRetry={() => call("retry_queue_item", { id: item.id })} onDelete={() => onDelete(item)} />;
  if (item.state === "work_failed") return <RetryOrDelete error={item.error} busy={busy} onRetry={() => call("retry_work", { id: item.id })} onDelete={() => onDelete(item)} />;
  if (item.state === "stopped") return <RetryOrDelete error={null} busy={busy} onRetry={() => call("retry_work", { id: item.id })} onDelete={() => onDelete(item)} />;
  if (item.state !== "proposed") return null;
  return (
    <div className="queue-actions">
      <button disabled={busy} onClick={() => call("confirm_queue_item", { id: item.id })}>Add</button>
      <button disabled={busy} onClick={() => call("delete_queue_item", { id: item.id })}>Discard</button>
    </div>
  );
}

// On the phone, where nothing is dragged, Move to top and Move to bottom.
function MoveButtons({ item, section, n, call, busy }: { item: QueueItem; section: QueueItem[]; n: number; call: QueueCall; busy: boolean }) {
  return (
    <div className="queue-actions">
      <button disabled={busy || n === 0} onClick={() => call("move_queue_item", { id: item.id, before: section[0].id })}>
        Move to top
      </button>
      <button disabled={busy || n === section.length - 1} onClick={() => call("move_queue_item", { id: item.id, before: null })}>
        Move to bottom
      </button>
    </div>
  );
}

// A triaging item moves too: it still holds every item below it from agents wherever it lands. So does a failed one.
const canMove = (item: QueueItem) => (item.state === "queued" && !item.starting) || item.state === "triaging" || item.state === "failed";

// What a click on a list row leaves alone: the controls in it do their own work.
const CONTROLS = "button, a, select, input, textarea, [role=menu], [role=menuitem]";

// An item of a section: a tile in the grid, with the title only, the hover text and the brief carrying the rest; a
// row in the list. `to` is the section a drop on it lands in. While a command runs on it, it says so with aria-busy.
function QueueRow({ item, section, n, to, env }: { item: QueueItem; section: QueueItem[]; n: number; to?: string; env: RowContext }) {
  const movable = !env.phone && canMove(item);
  const busy = env.busy.items.has(item.id);
  const liProps = { className: rowClass(item, movable, env.drag, env.open, hasOrb(item, env.unread)), "data-id": item.id, "data-to": inWorking(item) ? undefined : to, "data-movable": movable || undefined, "aria-busy": busy || undefined };
  if (env.grid)
    return (
      <li {...liProps} title={tileTitle(item, env.unread)} onClick={() => showItem(item, env)}>
        <ItemOrbs item={item} unread={env.unread} />
        <span className="muted">T{item.id}</span> <AutomergeFlame item={item} />
        {itemTitle(item)}
      </li>
    );
  const why = fableReason(item, env.verdicts);
  return (
    <li {...liProps} title={showItemHint(item)} onClick={(e) => !(e.target as Element).closest(CONTROLS) && showItem(item, env)}>
      <ItemOrbs item={item} unread={env.unread} />
      <div className="queue-body">
        <RowMeta item={item} env={env} />
        <button
          className="queue-title"
          onClick={(e) => {
            e.stopPropagation();
            showItem(item, env);
          }}
        >
          {why && <RobotHead title={why} />}
          <AutomergeFlame item={item} />
          {itemTitle(item)}
        </button>
        <RowActions item={item} env={env} />
        {env.phone && canMove(item) && <MoveButtons item={item} section={section} n={n} call={env.call} busy={busy} />}
      </div>
      <ItemLinks item={item} env={env} />
    </li>
  );
}

// A row of Next under the pointer puts the item before it; the rest of a section, at its bottom.
function dropAt(x: number, y: number, id: number): QueueDrag {
  const el = document.elementFromPoint(x, y);
  const li = el?.closest<HTMLElement>("li.queue-item[data-to]");
  if (li) return { id, before: Number(li.dataset.id), to: li.dataset.to! };
  const sec = el?.closest<HTMLElement>(".queue-section[data-to]");
  return { id, before: null, to: sec ? sec.dataset.to! : "" };
}

// How far to scroll a pane with box `r` in one frame for a pointer at `y`: down near its bottom edge, up near its top,
// faster the nearer.
function edgeScrollStep(r: DOMRect, y: number) {
  const close = (d: number) => Math.min(40, Math.max(0, 40 - d)); // 0 at 40 px from the edge, 40 at it or past it
  return ((close(r.bottom - y) - close(y - r.top)) / 40) * 15;
}

// The press a drag starts from, and the pointer and frame that scroll the pane while it is near the top or bottom edge.
type DragRefs = {
  start: { current: { id: number; x: number; y: number } | null };
  edge: { current: { el: HTMLElement; x: number; y: number; frame: number } };
  setDrag: (drag: QueueDrag | null) => void;
};

// Pointer capture stops the browser scrolling the pane, so scroll it here, one step a frame.
function scrollEdge(refs: DragRefs) {
  const e = refs.edge.current;
  const start = refs.start.current;
  const r = e.el.getBoundingClientRect();
  const step = edgeScrollStep(r, e.y);
  if (!start || !step) return (e.frame = 0);
  const before = e.el.scrollTop;
  e.el.scrollTop += step;
  if (e.el.scrollTop === before) return (e.frame = 0);
  refs.setDrag(dropAt(e.x, Math.min(Math.max(e.y, r.top + 1), r.bottom - 1), start.id));
  e.frame = requestAnimationFrame(() => scrollEdge(refs));
}

// A left mouse press on a movable row, outside its menus and links, may start a drag.
function pressedRow(e: PointerEvent) {
  const target = e.target as Element;
  const li = target.closest<HTMLElement>("li.queue-item[data-movable]");
  if (e.button !== 0 || e.pointerType !== "mouse" || !li || target.closest("select, input, a")) return null;
  return { id: Number(li.dataset.id), x: e.clientX, y: e.clientY };
}

// The drag starts once the pointer has gone 5 px from the press.
const pastSlop = (e: PointerEvent, start: { x: number; y: number }) => Math.abs(e.clientX - start.x) >= 5 || Math.abs(e.clientY - start.y) >= 5;

// What a drop does. A failed item has no brief to start: dropping it on Working does nothing. Dropping into Overnight
// marks the item overnight; dropping it from there into Next unmarks it.
function dropItem(drag: QueueDrag, items: QueueItem[], call: QueueCall) {
  const item = items.find((i) => i.id === drag.id);
  if (drag.to === "working") {
    if (item?.state !== "failed") call("start_queue_item", { id: drag.id });
  } else if (drag.to) placeItem(drag, !!item?.overnight, call);
}

// A drop into Next or Overnight: marks or unmarks the item overnight as it changes section, then moves it. The move
// waits for the mark, since a second command on an item that has one running does nothing; it is not made if the
// mark failed.
async function placeItem(drag: QueueDrag, wasOvernight: boolean, call: QueueCall) {
  const overnight = drag.to === "overnight";
  if (overnight !== wasOvernight && !(await call("set_queue_item_overnight", { id: drag.id, on: overnight }))) return;
  if (drag.before !== drag.id) call("move_queue_item", { id: drag.id, before: drag.before });
}

// A pointer move: starts the drag once past the slop, then follows the pointer with the drop and the edge scrolling.
function dragMove(e: PointerEvent<HTMLElement>, refs: DragRefs, drag: QueueDrag | null, endDrag: () => void) {
  const start = refs.start.current;
  if (start && !(e.buttons & 1)) return endDrag(); // released outside the queue before the drag began
  if (!start || (!drag && !pastSlop(e, start))) return;
  if (!drag) e.currentTarget.setPointerCapture(e.pointerId);
  refs.setDrag(dropAt(e.clientX, e.clientY, start.id));
  Object.assign(refs.edge.current, { el: e.currentTarget, x: e.clientX, y: e.clientY });
  if (!refs.edge.current.frame) refs.edge.current.frame = requestAnimationFrame(() => scrollEdge(refs));
}

// Dragging rows of the queue with the mouse. Pointer events, not HTML drag and drop: Tauri's window takes drag events
// for dropped files. Returns the drag under way and the handlers for the pane.
function useQueueDrag(items: QueueItem[], call: QueueCall) {
  const [drag, setDrag] = useState<QueueDrag | null>(null);
  const refs: DragRefs = {
    start: useRef(null),
    edge: useRef({ el: null!, x: 0, y: 0, frame: 0 }),
    setDrag,
  };
  const dragged = useRef(false);
  useEffect(() => () => cancelAnimationFrame(refs.edge.current.frame), []);
  const endDrag = () => {
    cancelAnimationFrame(refs.edge.current.frame);
    refs.edge.current.frame = 0;
    refs.start.current = null;
    setDrag(null);
  };
  const onPointerUp = () => {
    dragged.current = !!drag;
    setTimeout(() => (dragged.current = false));
    if (drag) dropItem(drag, items, call);
    endDrag();
  };
  return {
    drag,
    handlers: {
      onPointerDown: (e: PointerEvent) => void (refs.start.current = pressedRow(e) ?? refs.start.current),
      onPointerMove: (e: PointerEvent<HTMLElement>) => dragMove(e, refs, drag, endDrag),
      onPointerUp,
      onPointerCancel: endDrag,
      // The click that ends a drag does not open the item.
      onClickCapture: (e: MouseEvent) => void (dragged.current && e.stopPropagation()),
    },
  };
}

// Whether the item is listed under Working: it has a worker, or its worker is starting.
const inWorking = (i: QueueItem) => hasWorker(i) || i.starting;

// The items of each section. An overnight item that has started, or whose worker is starting, is under Working.
function queueSections(items: QueueItem[]) {
  const waiting = (i: QueueItem) => !inWorking(i) && i.state !== "review" && i.state !== "clarify";
  return {
    review: items.filter((i) => i.state === "review"),
    working: items.filter(inWorking),
    next: items.filter((i) => !i.overnight && waiting(i)),
    clarify: items.filter((i) => i.state === "clarify"),
    overnight: items.filter((i) => i.overnight && waiting(i)),
  };
}

// A section's content, folded away under its heading while Archive is open, or the chat's body folded under its bar.
export function Fold({ open, id, children }: { open: boolean; id?: string; children: ReactNode }) {
  return (
    <div id={id} className="slide queue-fold" data-open={open} inert={!open}>
      <div>{children}</div>
    </div>
  );
}

// A section's heading, coloured by its class, with `marks` after its label; while Archive is open, the only thing the
// section shows, and a button that closes Archive.
function SectionHeading({ label, dot, archive, onClose, marks }: { label: string; dot: "clarify" | "working" | "review" | "unread"; archive: boolean; onClose: () => void; marks?: ReactNode }) {
  return (
    <h3 className={`queue-heading-${dot}`}>
      {archive ? <button onClick={onClose}>{label}</button> : label}
      {marks}
    </h3>
  );
}

// Each limit's sad panda: its mark, and its hover text from the number allowed.
const LIMIT_PANDAS: [keyof FullLimits, PandaMark, (n: number) => string][] = [
  ["agents", "robot", (n) => `All ${n} workers busy`],
  ["wip", "wip", (n) => `All ${n} of this project's workers busy`],
  ["trees", "folder", (n) => `All ${n} working trees in use`],
];

// A heading's sad pandas: one for each limit in `full` that keeps an item from starting, and one while macOS memory
// pressure holds back every start, which the heading says once rather than on each row.
function HeadingPandas({ full, memory }: { full: FullLimits | null; memory: boolean }) {
  const pandas = LIMIT_PANDAS.flatMap(([key, mark, title]) => {
    const limit = full?.[key];
    return limit ? [<SadPanda key={key} mark={mark} title={title(limit[1])} />] : [];
  });
  if (memory) pandas.push(<SadPanda key="memory" mark="memory" title={MEMORY_SHORT} />);
  return pandas.length > 0 ? <span className="queue-pandas">{pandas}</span> : null;
}

function ItemList({ section, to, archive, env }: { section: QueueItem[]; to?: string; archive: boolean; env: RowContext }) {
  return (
    <Fold open={!archive}>
      <ol className="list">
        {section.map((i, n) => (
          <QueueRow key={i.id} item={i} section={section} n={n} to={to} env={env} />
        ))}
      </ol>
    </Fold>
  );
}

// A section that takes a drop, Next or Overnight, and its rows; its heading has a sad panda for each limit in `full`,
// and one while an item waits for memory.
function DropSection({ to, label, section, drag, archive, onClose, env, full = null }: { to: string; label: string; section: QueueItem[]; drag: QueueDrag | null; archive: boolean; onClose: () => void; env: RowContext; full?: FullLimits | null }) {
  const drop = drag?.to === to && drag.before === null;
  const memory = section.some((i) => i.waiting === MEMORY_SHORT);
  return (
    <section className={drop ? "queue-section drop" : "queue-section"} data-to={to}>
      <SectionHeading label={label} dot="unread" archive={archive} onClose={onClose} marks={<HeadingPandas full={full} memory={memory} />} />
      {section.length > 0 && <ItemList section={section} to={to} archive={archive} env={env} />}
    </section>
  );
}

// A section shown only while it has items, Review or Clarify.
function NonEmptySection({ label, dot, section, archive, onClose, env }: { label: string; dot: "clarify" | "review"; section: QueueItem[]; archive: boolean; onClose: () => void; env: RowContext }) {
  if (!section.length) return null;
  return (
    <section className="queue-section">
      <SectionHeading label={label} dot={dot} archive={archive} onClose={onClose} />
      <ItemList section={section} archive={archive} env={env} />
    </section>
  );
}

// How many of this project's items may be worked on at a time, up to the "Agents in parallel" setting.
function WorkingLimit({ project, limit, call, busy, onChange }: { project: string; limit: [number, number]; call: QueueCall; busy: boolean; onChange?: () => void }) {
  return (
    <label title="The most items of this project worked on at a time">
      Work in Progress Limit{" "}
      <select value={limit[0]} disabled={busy} onChange={(e) => (call("set_queue_working_limit", { project, n: Number(e.target.value) }), onChange?.())}>
        {Array.from({ length: limit[1] + 1 }, (_, n) => (
          <option key={n} value={n}>
            {n}
          </option>
        ))}
      </select>
    </label>
  );
}

// Below this heading width, "Work in Progress Limit" and its select no longer fit on one line beside "Working".
const WORKING_LIMIT_MIN_WIDTH = 300;

// True while the element is narrower than `min` pixels. Stays false where there is no ResizeObserver.
function useNarrow(el: RefObject<HTMLElement | null>, min: number) {
  const [narrow, setNarrow] = useState(false);
  useEffect(() => {
    if (typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(([entry]) => setNarrow(entry.contentRect.width < min));
    observer.observe(el.current!);
    return () => observer.disconnect();
  }, [min]);
  return narrow;
}

// The limit folded into a hamburger button that opens a small menu holding the same select.
function WorkingLimitMenu({ project, limit, call, busy }: { project: string; limit: [number, number]; call: QueueCall; busy: boolean }) {
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  useCloseOnEscapeOrOutside(open, box, setOpen);
  return (
    <div className="queue-limit-menu" ref={box}>
      <button className="queue-limit-button" aria-label="Work in Progress Limit" aria-expanded={open} title={`Work in Progress Limit: ${limit[0]}`} onClick={() => setOpen(!open)}>
        <MenuIcon />
      </button>
      {open && (
        <div className="queue-limit-popover">
          <WorkingLimit project={project} limit={limit} call={call} busy={busy} onChange={() => setOpen(false)} />
        </div>
      )}
    </div>
  );
}

function WorkingSection({ project, section, limit, drag, archive, onClose, env }: { project: string; section: QueueItem[]; limit: [number, number] | null; drag: QueueDrag | null; archive: boolean; onClose: () => void; env: RowContext }) {
  const head = useRef<HTMLDivElement>(null);
  const narrow = useNarrow(head, WORKING_LIMIT_MIN_WIDTH);
  const Limit = narrow ? WorkingLimitMenu : WorkingLimit;
  return (
    <section className={drag?.to === "working" ? "queue-section drop" : "queue-section"} data-to="working">
      <div className="queue-section-head queue-heading-working" ref={head}>
        <SectionHeading label="Working" dot="working" archive={archive} onClose={onClose} />
        {limit && !archive && <Limit project={project} limit={limit} call={env.call} busy={env.busy.project} />}
      </div>
      {section.length > 0 && <ItemList section={section} archive={archive} env={env} />}
    </section>
  );
}

// The queue's title, New item, and Pause or Resume, disabled while a command runs on the project (`busy`).
function QueueHead({ paused, busy, onPause, onNewItem }: { paused: boolean; busy: boolean; onPause: () => void; onNewItem: () => void }) {
  const pause = paused ? "Resume the queue" : "Pause the queue";
  return (
    <div className="queue-head">
      <h2>Queue</h2>
      <button className="queue-new" title="Add an item to the project's queue." onClick={onNewItem}>
        New item
      </button>
      <span className="queue-badges">
        <button className="queue-brief" aria-label={pause} title={pause} aria-pressed={paused} disabled={busy} onClick={onPause}>
          {paused ? <PlayIcon /> : <PauseIcon />}
        </button>
      </span>
    </div>
  );
}

// Why the project's queued items do not start (queue.rs `Ahead`): the project above it they wait for, with its count of
// items left, or the agent work line in the project list.
export type Ahead = { waits: [string, number] } | "below_line";

// Whether the queue is paused, else what it waits for, and the last error.
function QueueNotices({ paused, ahead, error }: { paused: boolean; ahead: Ahead | null; error: string | null }) {
  return (
    <>
      {paused && <p className="muted queue-ahead">Paused: no new item starts. Items already working carry on.</p>}
      {!paused && ahead === "below_line" && <p className="muted queue-ahead">Below the agent work line: no new item starts.</p>}
      {!paused && ahead && ahead !== "below_line" && (
        <p className="muted queue-ahead">
          Waiting for {ahead.waits[0]}: {plural(ahead.waits[1], "item", "items")} ahead
        </p>
      )}
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
    </>
  );
}

function queueClass(archive: boolean, grid: boolean, fit: boolean, width: number | null) {
  const oneCol = grid && width !== null && width < QUEUE_BREAKS.oneCol;
  return ["queue", archive && "archive-open", grid && "grid", grid && fit && "fit", oneCol && "one-col"].filter(Boolean).join(" ");
}

// Scrolls `listEl` to the bottom once the item the user added (`added` bumped) arrives in a list of `length` items.
function useScrollToAdded(listEl: { current: HTMLElement | null }, added: number, length: number) {
  const seenAdded = useRef(added);
  // The list length when an add happened, until the new item arrives and the list has scrolled to it.
  const pendingLen = useRef<number | null>(null);
  useEffect(() => {
    if (seenAdded.current !== added) {
      seenAdded.current = added;
      pendingLen.current = length;
    }
    if (pendingLen.current !== null && length > pendingLen.current && listEl.current) {
      listEl.current.scrollTop = listEl.current.scrollHeight;
      pendingLen.current = null;
    }
  }, [added, length]);
}

// On the phone, the drawer scrolls to the item the middle pane opens, so a link to T103 (from the chat) lands on its tile.
function useScrollToOpen(listEl: { current: HTMLElement | null }, open: number | null) {
  useEffect(() => {
    listEl.current?.querySelector(`.queue-item[data-id="${open}"]`)?.scrollIntoView({ block: "center" });
  }, [open]);
}

// Whether the project's Archive section is open (kept in localStorage per project, so switching projects shows each one's
// own state), opened by a link to an archived item, and whether it was ever opened for this project: it stays mounted once
// opened, so closing and reopening it animates without fetching it again.
function useArchiveOpen(project: string, target: ArchiveTarget | null) {
  const key = `queueArchive:${project}`;
  const read = () => ({ project, open: localStorage.getItem(key) === "1", mounted: false });
  const [state, setState] = useState(read);
  const current = state.project === project ? state : read();
  if (current !== state) setState(current);
  const setArchive = (next: boolean | ((open: boolean) => boolean)) => {
    const open = typeof next === "function" ? next(current.open) : next;
    try {
      if (open) localStorage.setItem(key, "1");
      else localStorage.removeItem(key);
    } catch {}
    setState({ ...current, open });
  };
  useEffect(() => void (target && setArchive(true)), [target]);
  if (current.open && !current.mounted) setState({ ...current, mounted: true });
  return { archive: current.open, setArchive, archiveMounted: current.mounted || current.open };
}

// The project's queue, at the right of the window, or a panel from the right on the phone. Queued, triaging and failed items move by
// dragging within Next, or on the phone by Move to top and Move to bottom. Dragging
// one to Working starts it as soon as a place is free. A selected (clicked) queued item does not start until a click
// elsewhere lets it go.
function QueueColumn({
  project,
  name,
  items,
  error,
  personas,
  phone,
  width,
  open,
  ahead,
  paused,
  limit,
  full,
  call,
  busy,
  added,
  onOpen,
  onDelete,
  onPr,
  unread,
  target,
  onTargetShown,
  openArchived,
  onOpenArchived,
  onNewItem,
  chat,
}: {
  // The shared chat, under the queue (chat.tsx).
  chat?: ReactNode;
  // An archived item a link was clicked to: the column opens its Archive section and the item in it.
  target: ArchiveTarget | null;
  onTargetShown: () => void;
  // The id of the archived item the middle pane shows, and what opens one there.
  openArchived: number | null;
  onOpenArchived: (o: OpenArchived) => void;
  // Keys (`unreadKey`) of the items the user has not opened, for the blue dots.
  unread: Set<string>;
  // The id of the project whose queue this is.
  project: string;
  name: string;
  items: QueueItem[];
  error: string | null;
  personas: Persona[] | null;
  phone: boolean;
  open: number | null;
  ahead: Ahead | null;
  paused: boolean;
  // How many items may be worked on at a time, and the "Agents in parallel" setting that bounds it.
  limit: [number, number] | null;
  // The limits that keep this project's queued items from starting, each shown as a sad panda on Next's heading.
  full: FullLimits | null;
  call: QueueCall;
  // The commands running on the items and the project, whose buttons are disabled meanwhile.
  busy: QueueBusy;
  // Bumped once per item the user adds: the list scrolls to the bottom when the new item arrives.
  added: number;
  onOpen: (id: number, brief?: boolean) => void;
  onDelete: (item: QueueItem) => void;
  onPr: (number: number, cwd: string) => void;
  onNewItem: () => void;
  // The dragged desktop width, or null where the queue is an overlay.
  width: number | null;
}) {
  const { drag, handlers } = useQueueDrag(items, call);
  const { archive, setArchive, archiveMounted } = useArchiveOpen(project, target);
  const [deleted, setDeleted] = useState(!!target?.deleted);
  // A discarded target is listed only with discarded items shown.
  useEffect(() => void (target?.deleted && setDeleted(true)), [target]);
  // The phone and a narrow queue show tiles, a wide one the list; the archive is always a list.
  const fit = width !== null && width < QUEUE_BREAKS.grid;
  const grid = (phone || fit) && !archive;
  const verdicts = useVerdicts();
  const listEl = useRef<HTMLElement>(null);
  useSavedScroll(listEl, `queueScroll:${project}`, items.length > 0);
  useScrollToAdded(listEl, added, items.length);
  useScrollToOpen(listEl, phone ? open : null);
  const { review, working, next, clarify, overnight } = queueSections(items);
  const env: RowContext = { items, phone, grid, open, drag, unread, personas, verdicts, call, busy, onOpen, onDelete, onPr };
  const closeArchive = () => setArchive(false);
  const sectionProps = { archive, onClose: closeArchive, env };

  return (
    <aside id="queue" ref={listEl} className={queueClass(archive, grid, fit, width)} aria-label={`Queue of ${name}`} tabIndex={-1} {...handlers}>
      <QueueHead
        paused={paused}
        busy={busy.project}
        onPause={() => call("set_queue_paused", { project, on: !paused })}
        onNewItem={onNewItem}
      />
      <QueueNotices paused={paused} ahead={ahead} error={error} />
      <NonEmptySection label="Review" dot="review" section={review} {...sectionProps} />
      <WorkingSection project={project} section={working} limit={limit} drag={drag} {...sectionProps} />
      <DropSection to="next" label="Next" section={next} drag={drag} full={full} {...sectionProps} />
      <NonEmptySection label="Clarify" dot="clarify" section={clarify} {...sectionProps} />
      <DropSection to="overnight" label="Overnight" section={overnight} drag={drag} {...sectionProps} />
      <section className="queue-section queue-archive">
        <h3>
          <button aria-expanded={archive} onClick={() => setArchive((a) => !a)}>
            Archive
          </button>
          {archive && (
            <label className="queue-archive-deleted">
              <input type="checkbox" checked={deleted} onChange={(e) => setDeleted(e.target.checked)} /> Show discarded items
            </label>
          )}
        </h3>
        {/* Mounted when first opened, so the archive is fetched only then. */}
        <Fold open={archive}>{archiveMounted && <QueueArchive project={project} target={target} deleted={deleted} onTargetShown={onTargetShown} openId={openArchived} onOpenArchived={onOpenArchived} />}</Fold>
      </section>
      {chat}
    </aside>
  );
}

// Archived items by group, in the order of each group's newest item; the group's first item leads it. The archive
// loads a page at a time, so a group can be split across two pages; the groups are rebuilt from every row loaded so
// far, so its items join it once the next page arrives.
function archiveGroups(items: ArchivedItem[]) {
  const groups = new Map<number, ArchivedItem[]>();
  for (const i of items) {
    const g = i.group_id ?? i.id;
    groups.set(g, [...(groups.get(g) ?? []), i]);
  }
  return [...groups.values()].map((g) => g.sort((a, b) => a.id - b.id));
}

// One archived item in the queue's Archive: only its title; a click opens it in the middle pane.
function ArchivedRow({ item, group, open, onOpen }: { item: ArchivedItem; group: number; open: boolean; onOpen: (o: OpenArchived) => void }) {
  return (
    <div data-id={item.id} className={open ? "queue-item archived open" : "queue-item archived"}>
      <button className="queue-title" aria-current={open || undefined} onClick={() => onOpen({ item, group })}>
        <span className="muted">T{item.id}</span> {itemTitle(item)}
      </button>
    </div>
  );
}

// How many archived items the archive loads at a time.
const ARCHIVE_PAGE = 100;

// The project's archived items and conversations, newest first, each by its title, the items a group spawned indented
// under its first; a page at a time, the next loaded when the list's end scrolls into view; narrowed to the titles
// that contain the search box's text. A link to one opens it in the middle pane.
function QueueArchive({ project, target, deleted, onTargetShown, openId, onOpenArchived }: { project: string; target: ArchiveTarget | null; deleted: boolean; onTargetShown: () => void; openId: number | null; onOpenArchived: (o: OpenArchived) => void }) {
  const [items, setItems] = useState<ArchivedItem[] | null>(null);
  const [hasMore, setHasMore] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [search, setSearch] = useState("");
  const list = useRef<HTMLOListElement>(null);
  const end = useRef<HTMLLIElement>(null);
  // Bumped when the list starts over, so a page asked for before then is dropped; `busy` while a page is loading.
  const generation = useRef(0);
  const busy = useRef(false);
  const shown = useRef<string | null>(null);
  const groups = items ? archiveGroups(items) : [];
  useEffect(() => {
    const id = setTimeout(() => setSearch(query.trim()), 200);
    return () => clearTimeout(id);
  }, [query]);
  // A link to an item the search would hide clears the search.
  useEffect(() => void (target && (setQuery(""), setSearch(""))), [target]);
  const load = (offset: number, untilId: number | null) => {
    if (offset === 0) generation.current++;
    else if (busy.current) return;
    const g = generation.current;
    busy.current = true;
    invoke<ArchivedItem[]>("list_archived_queue", { project, deleted, search: search || null, offset, limit: ARCHIVE_PAGE, untilId }).then(
      (r) => {
        if (g !== generation.current) return;
        busy.current = false;
        setItems((old) => (offset === 0 ? r : [...(old ?? []), ...r]));
        setHasMore(r.length >= ARCHIVE_PAGE);
        setError(null);
      },
      (e) => {
        if (g !== generation.current) return;
        busy.current = false;
        setError(String(e));
      },
    );
  };
  // Starts over when the project, the discarded toggle or the search changes, and loads down to a linked item that is
  // not loaded yet.
  const key = `${project}\n${deleted}\n${search}`;
  useEffect(() => {
    const missing = target && !items?.some((i) => i.id === target.id);
    if (shown.current === key && !missing) return;
    shown.current = key;
    load(0, target?.id ?? null);
  }, [key, target]);
  useEffect(() => {
    const sentinel = end.current;
    if (!sentinel || !hasMore || typeof IntersectionObserver === "undefined") return;
    // The viewport as root: an intersection is clipped by every scrolling ancestor, whichever of them scrolls.
    const seen = new IntersectionObserver((e) => e.some((x) => x.isIntersecting) && load(items?.length ?? 0, null));
    seen.observe(sentinel);
    return () => seen.disconnect();
  }, [items, hasMore]);
  useEffect(() => {
    const row = target && list.current?.querySelector<HTMLElement>(`[data-id="${target.id}"]`);
    const group = target && groups.find((g) => g.some((i) => i.id === target.id));
    if (!row || !group) return;
    const item = group.find((i) => i.id === target.id)!;
    onOpenArchived({ item, group: group[0] === item ? group.length : 1 });
    // Scroll once the archive has finished opening, so the row is centred where it comes to rest.
    const opening = (row.closest(".queue")?.getAnimations({ subtree: true }) ?? []).filter((a) => a instanceof CSSTransition);
    Promise.allSettled(opening.map((a) => a.finished)).then(() => row.scrollIntoView({ block: "center" }));
    onTargetShown();
  }, [items, target]);
  const row = (i: ArchivedItem, group: number) => <ArchivedRow item={i} group={group} open={openId === i.id} onOpen={onOpenArchived} />;
  return (
    <>
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      <input type="search" className="queue-archive-search" placeholder="Search titles" aria-label="Search archived titles" value={query} onChange={(e) => setQuery(e.target.value)} />
      {items?.length === 0 && <p className="muted queue-empty">{search ? "No titles match." : "Nothing archived yet."}</p>}
      <ol className="list" ref={list}>
        {groups.map(([head, ...rest]) => (
          <li key={head.id} className="queue-archive-item">
            {row(head, rest.length + 1)}
            {rest.length > 0 && (
              <ol className="list queue-archive-spawned">
                {rest.map((i) => (
                  <li key={i.id} className="queue-archive-item">
                    {row(i, 1)}
                  </li>
                ))}
              </ol>
            )}
          </li>
        ))}
        {hasMore && <li ref={end} className="queue-archive-more" aria-hidden="true" />}
      </ol>
    </>
  );
}

// One of an item's images, read from the Mac.
function QueueImage({ path, n }: { path: string; n: number }) {
  const [shown, setShown] = useState<{ url?: string; error?: string }>({});
  useEffect(() => {
    let live = true;
    invoke<string>("queue_image", { path }).then((url) => live && setShown({ url }), (e) => live && setShown({ error: String(e) }));
    return () => void (live = false);
  }, [path]);
  if (shown.url) return <ZoomImage src={shown.url} alt={`Image ${n}`} />;
  return <p className={shown.error ? "error" : "muted"}>{shown.error ? `Image ${n} not shown: ${shown.error}` : `Loading image ${n}…`}</p>;
}

type HistoryEntry = { at: string; kind: "note" | "renamed"; text: string };

// The item's notes and renames, closed until opened; nothing when it has none.
function ItemHistory({ item }: { item: QueueItem }) {
  const [entries, setEntries] = useState<HistoryEntry[]>([]);
  useEffect(() => {
    let live = true;
    invoke<HistoryEntry[]>("queue_history", { id: item.id }).then((h) => live && setEntries(h), () => live && setEntries([]));
    return () => void (live = false);
  }, [item.id, item.updated_at]);
  if (!entries.length) return null;
  return (
    <details className="brief-history">
      <summary>History ({entries.length})</summary>
      <ol>
        {entries.map((e, n) => (
          <li key={n}>
            <time dateTime={e.at}>{new Date(e.at).toLocaleString([], { dateStyle: "medium", timeStyle: "short" })}</time>
            <p className="brief-text">{e.kind === "renamed" ? `Renamed. It was titled: ${e.text}` : e.text}</p>
          </li>
        ))}
      </ol>
    </details>
  );
}

// The item's state, then its category and whether it waits for the night or is paused.
function BriefStateLine({ item }: { item: QueueItem }) {
  return (
    <p className={`queue-state ${item.state}`}>
      {QUEUE_LABEL[item.state]}
      {item.category && <span className={`queue-kind kind-${item.category}`}>{CATEGORY_LABEL[item.category]}</span>}
      {item.overnight && <span className="queue-kind kind-overnight">Overnight</span>}
      {item.paused && <span className="queue-kind kind-paused">Paused</span>}
    </p>
  );
}

// A queued item's Request changes, Overnight and Pause.
function QueuedButtons({ item, call, busy }: { item: QueueItem; call: QueueCall; busy: boolean }) {
  return (
    <>
      <button className="primary" disabled={busy} onClick={() => call("hold_queue_item", { id: item.id })}>Request changes</button>
      <button aria-pressed={item.overnight} disabled={busy} onClick={() => call("set_queue_item_overnight", { id: item.id, on: !item.overnight })}>
        {item.overnight ? "Overnight: starts after 3 am when the queues are empty" : "Overnight"}
      </button>
      <button aria-pressed={item.paused} disabled={busy} onClick={() => call("set_queue_item_paused", { id: item.id, on: !item.paused })}>
        {item.paused ? "Resume" : "Pause"}
      </button>
    </>
  );
}

// A held item's Cancel, which drops the note and puts the item back, and Send to triage.
function HoldButtons({ note, sending, onCancel, onSend }: { note: string; sending: boolean; onCancel: () => void; onSend: () => void }) {
  return (
    <>
      <button disabled={sending} onClick={onCancel}>
        Cancel
      </button>
      <button disabled={!note.trim() || sending} onClick={onSend}>
        {sending ? "Sending…" : "Send to triage"}
      </button>
    </>
  );
}

// Moves the item to another of the user's live projects.
function MoveToProject({ item, projects, call, busy, onMoved }: { item: QueueItem; projects: Project[]; call: QueueCall; busy: boolean; onMoved: () => void }) {
  return (
    <select aria-label="Move to project" value="" disabled={busy} onChange={async (e) => (await call("move_queue_item_to_project", { id: item.id, project: e.target.value })) && onMoved()}>
      <option value="" disabled>
        Move to project…
      </option>
      {projects
        .filter((p) => !p.archived && p.id !== item.project_id)
        .map((p) => (
          <option key={p.id} value={p.id}>
            {p.name}
          </option>
        ))}
    </select>
  );
}

// An item waiting on its checks: marked done or failed by hand, or sent back to the queue.
function ChecksButtons({ item, call, busy }: { item: QueueItem; call: QueueCall; busy: boolean }) {
  const leave = (to: string) => call("leave_checks", { id: item.id, to });
  return (
    <>
      <button disabled={busy} onClick={() => leave("done")}>Mark done</button>
      <button disabled={busy} onClick={() => leave("failed")}>Mark failed</button>
      <button disabled={busy} onClick={() => leave("queued")}>Back to queue</button>
    </>
  );
}

// Retry for a failed triage, or for work that failed or was stopped; nothing in any other state.
function RetryButton({ item, call, busy }: { item: QueueItem; call: QueueCall; busy: boolean }) {
  if (item.state === "failed") return <button disabled={busy} onClick={() => call("retry_queue_item", { id: item.id })}>Retry</button>;
  if (item.state === "work_failed" || item.state === "stopped") return <button disabled={busy} onClick={() => call("retry_work", { id: item.id })}>Retry</button>;
  return null;
}

// "Do it now": its worker starts in the back end, and the button says so while the command runs and until the worker
// runs. `running`: the command running on the item, if any; any of them disables the button.
function StartNow({ item, call, running }: { item: QueueItem; call: QueueCall; running: string | undefined }) {
  const starting = running === "start_queue_item_now" || item.starting;
  return (
    <button disabled={!!running || item.starting} onClick={() => call("start_queue_item_now", { id: item.id })}>
      {starting ? "Starting…" : "Do it now"}
    </button>
  );
}

// What a held item sends to its triager: the note, kept as a draft per item, and whether it is being sent.
function useRevision(item: QueueItem, call: QueueCall) {
  const [note, setNote] = useDraft(item.project_id, `brief:${item.id}`);
  const [sending, setSending] = useState(false);
  const send = async () => {
    if (!note.trim() || sending) return;
    setSending(true);
    if (await call("revise_queue_item", { id: item.id, note: note.trim() })) setNote("");
    setSending(false);
  };
  return { note, setNote, sending, send };
}
type Revision = ReturnType<typeof useRevision>;

// The item's brief, read again whenever the item changes; why it could not be read in its place.
function useBrief(item: QueueItem) {
  const [brief, setBrief] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    invoke<string>("queue_brief", { id: item.id }).then((b) => live && setBrief(b), (e) => live && setBrief(`The ticket could not be read: ${String(e)}`));
    return () => void (live = false);
  }, [item.id, item.updated_at]);
  return brief;
}

// The buttons for what can be done to the item in its state, then Archive and Delete; all disabled while a command
// (`running`) runs on the item.
function BriefActions({ item, projects, call, running, revision, chat, brief, onMoved, onArchive, onDelete }: { item: QueueItem; projects: Project[]; call: QueueCall; running: string | undefined; revision: Revision; chat: ChatStarter; brief: string | null; onMoved: () => void; onArchive: () => void; onDelete: () => void }) {
  const waiting = item.state === "queued" || item.state === "hold";
  const busy = !!running;
  const cancelHold = () => (revision.setNote(""), call("unhold_queue_item", { id: item.id }));
  return (
    <div className="brief-actions">
      {item.state === "queued" && <QueuedButtons item={item} call={call} busy={busy} />}
      {item.state === "hold" && <HoldButtons note={revision.note} sending={revision.sending || busy} onCancel={cancelHold} onSend={revision.send} />}
      {waiting && <StartNow item={item} call={call} running={running} />}
      {waiting && <MoveToProject item={item} projects={projects} call={call} busy={busy} onMoved={onMoved} />}
      {item.state === "proposed" && (
        <button className="primary" disabled={busy} onClick={() => call("confirm_queue_item", { id: item.id })}>
          Add
        </button>
      )}
      {item.state === "checks" && <ChecksButtons item={item} call={call} busy={busy} />}
      <RetryButton item={item} call={call} busy={busy} />
      <ChatButton item={item} projects={projects} brief={brief} chat={chat} busy={busy} />
      <button disabled={busy} onClick={onArchive}>Archive</button>
      <button className="close" disabled={busy} onClick={onDelete}>Delete</button>
    </div>
  );
}

// A review item's Chat button, and the dialog it opens; nothing for an item in another state.
function ChatButton({ item, projects, brief, chat, busy }: { item: QueueItem; projects: Project[]; brief: string | null; chat: ChatStarter; busy: boolean }) {
  const dialog = useDialogButton();
  if (item.state !== "review") return null;
  return (
    <>
      <button ref={dialog.button} disabled={busy} onClick={() => (chat.onOpen(), dialog.show())}>
        Chat
      </button>
      {dialog.open && <BriefChatDialog item={item} projects={projects} brief={brief} chat={chat} onClose={dialog.close} />}
    </>
  );
}

// The New chat dialog for a conversation about the item: what it asked for, its brief, its branch and its pull request
// go ahead of what the user types.
function BriefChatDialog({ item, projects, brief, chat, onClose }: { item: QueueItem; projects: Project[]; brief: string | null; chat: ChatStarter; onClose: () => void }) {
  const title = itemTitle(item);
  return (
    <NewItemDialog
      project={item.project_id}
      name={projects.find((p) => p.id === item.project_id)?.name ?? ""}
      talk
      subject={`T${item.id} ${title}`}
      draft={`talk:item:${item.id}`}
      error={chat.error}
      onAdd={(text, images, model) => chat.onStart(`${chatPreamble(item, title, brief)}\n\n${text}`, images, model)}
      onClose={onClose}
    />
  );
}

const chatPreamble = (item: QueueItem, title: string, brief: string | null) =>
  [
    `About queue item T${item.id} (${title}), in state ${item.state}${item.branch ? `, branch ${item.branch}` : ""}${item.pr_number ? `, pull request #${item.pr_number}${item.pr_url ? ` (${item.pr_url})` : ""}` : ""}.`,
    `What was asked for:\n${item.text}`,
    `The brief:\n${brief || "No brief."}`,
  ].join("\n\n");

// A held item's box for what should change; Cmd or Ctrl with Enter sends it.
function RevisionBox({ revision: { note, setNote, sending, send } }: { revision: Revision }) {
  return (
    <div className="brief-change">
      <label htmlFor="brief-note">What should change?</label>
      <DictatedTextarea id="brief-note" value={note} autoFocus readOnly={sending} onValue={setNote}
        onKeyDown={(e) => {
          if (e.key === "Enter" && (e.metaKey || e.ctrlKey) && !e.nativeEvent.isComposing) {
            e.preventDefault();
            send();
          }
        }}
      />
    </div>
  );
}

// A clarify item says why it waits: the worker found the brief wrong, or the triager asked questions.
function ClarifyReason({ item }: { item: QueueItem }) {
  if (item.state !== "clarify") return null;
  if (item.clarify.length === 0)
    return (
      <>
        <h3>The ticket was wrong</h3>
        <p className="muted">A worker found that this ticket cannot be done as written; its report is below. Nothing starts until a conversation with you settles what to do and sends it back to triage. Starting the conversation…</p>
      </>
    );
  return (
    <>
      <h3>Questions for you</h3>
      <p className="muted">The triager found this item unclear. A conversation asks you its questions, writes your answers into the item's text with you and sends it back to triage. Starting the conversation…</p>
    </>
  );
}

// The item's pull request while it waits on checks or review, and why its triage or work failed.
function BriefNotices({ item, onPr }: { item: QueueItem; onPr: (number: number, cwd: string) => void }) {
  return (
    <>
      {(item.state === "checks" || item.state === "review") && item.pr_number && <QueuePrLink item={item} onPr={onPr} />}
      {item.error && (item.state === "failed" || item.state === "work_failed") && <p className="error">{item.error}</p>}
    </>
  );
}

// What the user, or the conversation that added the item, asked for: its text and images.
function AskedFor({ item }: { item: QueueItem }) {
  return (
    <>
      <h3>{item.added_by ? "What a conversation added" : "What you asked for"}</h3>
      {item.added_by && <p className="muted">Added without asking you, by the conversation “{item.added_by}”.</p>}
      {item.text && <Markdown text={item.text} />}
      {item.images.length > 0 && (
        <div className="brief-images">
          {item.images.map((p, n) => (
            <QueueImage key={p} path={p} n={n + 1} />
          ))}
        </div>
      )}
    </>
  );
}

// The changes the user asked for and the worker's report, each where there is one.
function ItemReports({ item }: { item: QueueItem }) {
  return (
    <>
      {item.note && (
        <>
          <h3>Changes asked for</h3>
          <p className="brief-text">{item.note}</p>
        </>
      )}
      {item.worker_report && (
        <>
          <h3>The worker's report</h3>
          <p className="brief-text">{item.worker_report}</p>
        </>
      )}
    </>
  );
}

// The brief and the model picked for it, or that a proposed item has none yet.
function BriefText({ item, brief }: { item: QueueItem; brief: string | null }) {
  if (item.state === "proposed" && !item.description) return <p className="muted">Not written yet.</p>;
  return (
    <>
      {(item.model || item.model_reason) && <p className="muted">Model: {[item.model, item.model_reason].filter(Boolean).join(" — ")}</p>}
      {item.description && <p className="muted">Auto-merge: {[item.automerge ? "yes" : "no", item.automerge_reason].filter(Boolean).join(" — ")}</p>}
      {brief ? <Markdown text={brief} /> : <p className="muted">No ticket.</p>}
    </>
  );
}

// An item in the middle pane: Request changes, Archive and Delete, then what the user wrote, then the brief.
function BriefView({
  item,
  error,
  personas,
  projects,
  call,
  running,
  chat,
  onDelete,
  onArchive,
  onMoved,
  onPr,
}: {
  item: QueueItem;
  error: string | null;
  personas: Persona[] | null;
  projects: Project[];
  call: QueueCall;
  // The command running on the item, if any: its buttons are disabled meanwhile.
  running: string | undefined;
  chat: ChatStarter;
  onDelete: () => void;
  onArchive: () => void;
  onMoved: () => void;
  onPr: (number: number, cwd: string) => void;
}) {
  const revision = useRevision(item, call);
  const brief = useBrief(item);
  useShowPane({ kind: "brief", key: String(item.id), name: itemTitle(item), pane: null });
  return (
    <div className="brief">
      <h2>{itemTitle(item)}</h2>
      <BriefStateLine item={item} />
      {hasMenus(item) && <ItemBadges item={item} personas={personas} call={call} busy={!!running} />}
      <BriefNotices item={item} onPr={onPr} />
      <BriefActions item={item} projects={projects} call={call} running={running} revision={revision} chat={chat} brief={brief} onMoved={onMoved} onArchive={onArchive} onDelete={onDelete} />
      {item.state === "hold" && <RevisionBox revision={revision} />}
      <ClarifyReason item={item} />
      <ItemHistory item={item} />
      <AskedFor item={item} />
      <ItemReports item={item} />
      <h3>Ticket</h3>
      <BriefText item={item} brief={brief} />
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
    </div>
  );
}

export { AgentDot, ArchiveItemDialog, BriefView, DeleteItemDialog, Dot, itemRank, NewItemDialog, QueueColumn, RobotHead, TALK_HINT };
