import { useEffect, useRef, useState, type ReactNode } from "react";
import { invoke, isRemote } from "./transport";
import { type ArchivedItem, type ArchiveTarget, hasWorker, itemTitle, MODELS, type Persona, plural, type Project, QUEUE_BREAKS, type QueueCall, type QueueItem, SadPanda, type ToolCount, unreadKey, useDraft, useSavedScroll, useVerdicts } from "./util";
import { GridIcon, ListIcon, PauseIcon, PlayIcon } from "./icons";
import { AddImageButton, ImageField, useImages, ZoomImage } from "./images";
import { Markdown } from "./markdown";
import { ArchiveRow } from "./metrics";

// A small dot on the row that needs the user: red where something waits on them, blue where something changed that they have not opened.
const DOT_LABELS = { asking: "Waiting for you", ready: "Ready to merge", unread: "Unread" };
const Dot = ({ kind }: { kind: keyof typeof DOT_LABELS }) => (
  <span className={kind === "unread" ? "dot unread" : "dot"} role="img" aria-label={DOT_LABELS[kind]} title={DOT_LABELS[kind]} />
);
const SIZES = ["paper cut", "small", "large", "x-large"];

// How far a queue item has come, for its blue dot: 1 once it is briefed, 2 once its pull request is open, 3 once it is
// in review. Going back to checks lowers it, so its next review is blue again.
const itemRank = (i: QueueItem) => (i.state === "review" ? 3 : i.state === "checks" ? 2 : ["queued", "working", "work_failed", "stopped"].includes(i.state) ? 1 : 0);

// The 🤖 for Fable's work: an item a Fable conversation added, or a pull request the judge lets merge by itself.
function RobotHead({ title }: { title: string }) {
  return (
    <span className="robot-head" title={title} aria-label={title} role="img">
      🤖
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
function NewItemDialog({ project, name, talk, error, onAdd, onClose }: { project: string; name: string; talk?: boolean; error: string | null; onAdd: (text: string, images: string[], model?: string) => Promise<boolean>; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const box = useRef<HTMLTextAreaElement>(null);
  const [text, setText] = useDraft(project, talk ? "talk" : "item");
  const [sending, setSending] = useState(false);
  // A conversation starts on Opus unless another model is picked.
  const [model, setModel] = useState("opus");
  const pictures = useImages(box);
  const canAdd = (!!text.trim() || pictures.ready) && !pictures.uploading && !sending;
  useEffect(() => dialog.current?.showModal(), []);

  async function add() {
    if (!canAdd) return;
    setSending(true);
    if (await onAdd(text.trim(), pictures.images.flatMap((i) => (i.path ? [i.path] : [])), talk ? model : undefined)) (setText(""), dialog.current?.close());
    else setSending(false);
  }

  return (
    <dialog
      ref={dialog}
      className="connect settings request ask"
      aria-labelledby="new-item-title"
      onClose={onClose}
    >
      <h2 id="new-item-title">{talk ? "New chat" : "New item"}</h2>
      <p className="muted">{talk ? `${TALK_HINT} It works in ${name}.` : `Added to the bottom of the queue of ${name}. Harness then reads a little of the code and writes a brief for it.`}</p>
      <ImageField state={pictures} disabled={sending} />
      <textarea
        ref={box}
        aria-labelledby="new-item-title"
        placeholder={talk ? "What do you want to ask, or get done?" : "What should be done?"}
        value={text}
        readOnly={sending}
        autoFocus
        onChange={(e) => setText(e.target.value)}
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
      <p>This removes the item and its brief from the queue and cannot be undone.</p>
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
      <p>
        {hasWorker(item) || item.state === "talking" ? "Its agent is closed. " : ""}It leaves the queue and its working tree goes back to the pool.
        {item.pr_number ? ` Pull request #${item.pr_number} can stay open or be closed on GitHub.` : ""}
      </p>
      {error && !archiving && <p className="error">{error}</p>}
      <div className="settings-row settings-actions">
        <button type="button" className="close" disabled={archiving} onClick={() => dialog.current?.close()}>
          Cancel
        </button>
        {item.pr_number ? (
          <>
            <button type="button" className="close" disabled={archiving} onClick={() => archive(true)}>
              Archive and close #{item.pr_number}
            </button>
            <button type="button" className="close" disabled={archiving} data-primary onClick={() => archive(false)}>
              {archiving ? "Archiving…" : `Archive, keep #${item.pr_number} open`}
            </button>
          </>
        ) : (
          <button type="button" className="close" disabled={archiving} data-primary onClick={() => archive(false)}>
            {archiving ? "Archiving…" : "Archive item"}
          </button>
        )}
      </div>
    </dialog>
  );
}

// An item's model, persona and size, each a menu that changes it in place, and `children` after them.
function ItemBadges({ item, personas, call, children }: { item: QueueItem; personas: Persona[] | null; call: QueueCall; children?: ReactNode }) {
  const set = (field: string, value: string) => call("set_queue_item", { id: item.id, field, value });
  return (
    <span className="queue-badges">
      <select className="queue-badge model" aria-label="Model" title={item.model_reason ?? "Model"} value={item.model ?? ""} onChange={(e) => set("model", e.target.value)}>
        {!item.model && <option value="">No model</option>}
        {MODELS.map((m) => (
          <option key={m} value={m}>
            {m}
          </option>
        ))}
      </select>
      <select className="queue-badge" aria-label="Persona" value={item.persona ?? ""} onChange={(e) => set("persona", e.target.value)}>
        <option value="">No persona</option>
        {(personas ?? []).map((p) => (
          <option key={p.name} value={p.name}>
            {p.name}
          </option>
        ))}
        {item.persona && !personas?.some((p) => p.name === item.persona) && <option value={item.persona}>{item.persona}</option>}
      </select>
      {item.size && (
        <select className="queue-badge" aria-label="Size" value={item.size} onChange={(e) => set("size", e.target.value)}>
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

// A checks item's pull request: opens in Harness when the folder is on this Mac, else in the browser.
function QueuePrLink({ item, onPr }: { item: QueueItem; onPr: (number: number, cwd: string) => void }) {
  return (
    <a
      className="queue-pr"
      href={item.pr_url ?? undefined}
      onClick={(e) => {
        e.preventDefault();
        if (item.pr_folder && !isRemote) onPr(item.pr_number!, item.pr_folder);
        else if (item.pr_url) invoke("open_url", { url: item.pr_url }).catch(() => {});
      }}
    >
      Pull request #{item.pr_number}
    </a>
  );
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
  call,
  added,
  onOpen,
  onDelete,
  onPr,
  unread,
  target,
  onTargetShown,
  onNewItem,
}: {
  // An archived item a link was clicked to: the column opens its Archive section and the item in it.
  target: ArchiveTarget | null;
  onTargetShown: () => void;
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
  ahead: [string, number] | null;
  paused: boolean;
  // How many items may be worked on at a time, and the "Agents at once" setting that bounds it.
  limit: [number, number] | null;
  call: QueueCall;
  // Bumped once per item the user adds: the list scrolls to the bottom when the new item arrives.
  added: number;
  onOpen: (id: number, brief?: boolean) => void;
  onDelete: (item: QueueItem) => void;
  onPr: (number: number, cwd: string) => void;
  onNewItem: () => void;
  // The dragged desktop width, or null where the queue is an overlay.
  width: number | null;
}) {
  // The item being dragged and where it would land: before the row `before`, or at the bottom of section `to`.
  const [drag, setDrag] = useState<{ id: number; before: number | null; to: string } | null>(null);
  const dragStart = useRef<{ id: number; x: number; y: number } | null>(null);
  // The grid of tiles, remembered per device; the phone starts on the grid, other devices on the list.
  const [gridOn, setGridOn] = useState(() => (localStorage.getItem("queueView") ?? (phone ? "grid" : "list")) === "grid");
  useEffect(() => localStorage.setItem("queueView", gridOn ? "grid" : "list"), [gridOn]);
  // Whether the Archive section is open, every other section collapsed to its heading above it.
  const [archive, setArchive] = useState(false);
  useEffect(() => void (target && setArchive(true)), [target]);
  // The archive stays mounted once opened, so closing and reopening it animates without fetching it again.
  const [archiveMounted, setArchiveMounted] = useState(false);
  if (archive && !archiveMounted) setArchiveMounted(true);
  // A narrow queue shows the grid without saving it, so the saved view returns when it is widened.
  const fit = width !== null && width < QUEUE_BREAKS.grid;
  // The archive is a list, whichever view the queue is in.
  const grid = (gridOn || fit) && !archive;
  const verdicts = useVerdicts();
  const dragged = useRef(false);
  const listEl = useRef<HTMLElement>(null);
  useSavedScroll(listEl, `queueScroll:${project}`, items.length > 0);
  const seenAdded = useRef(added);
  // The list length when an add happened, until the new item arrives and the list has scrolled to it.
  const pendingLen = useRef<number | null>(null);
  useEffect(() => {
    if (seenAdded.current !== added) {
      seenAdded.current = added;
      pendingLen.current = items.length;
    }
    if (pendingLen.current !== null && items.length > pendingLen.current && listEl.current) {
      listEl.current.scrollTop = listEl.current.scrollHeight;
      pendingLen.current = null;
    }
  }, [added, items.length]);
  // The pointer during a drag and the frame that scrolls the pane while it is near the top or bottom edge.
  const edge = useRef<{ el: HTMLElement; x: number; y: number; frame: number }>({ el: null!, x: 0, y: 0, frame: 0 });
  useEffect(() => () => cancelAnimationFrame(edge.current.frame), []);
  const move = (id: number, before: number | null) => call("move_queue_item", { id, before });
  const working = items.filter(hasWorker);
  const [held, setHeld] = useState<number | null>(null);
  useEffect(() => {
    if (held === null) return;
    invoke("select_queue_item", { id: held, on: true }).catch(() => {});
    // Capture phase, so a click in a terminal, which stops its events, still lets the item go.
    const away = (e: PointerEvent) => !(e.target as Element).closest?.(`li.queue-item[data-id="${held}"]`) && setHeld(null);
    document.addEventListener("pointerdown", away, true);
    return () => {
      document.removeEventListener("pointerdown", away, true);
      invoke("select_queue_item", { id: held, on: false }).catch(() => {});
    };
  }, [held]);
  // An item that started, moved to another state, or belongs to another project is no longer held.
  useEffect(() => {
    if (held !== null && !items.some((i) => i.id === held && i.state === "queued")) setHeld(null);
  }, [items, held]);

  // The running items a queued item waits for, as pick-up decides it (queue.rs `to_start`): their briefs change the
  // same part of a file. The back end works this out each time the list is read. Empty when nothing blocks it.
  function blockers(item: QueueItem) {
    const by = items.filter((b) => item.overlaps.includes(b.id) && b.state === "working");
    return by.length ? `Waiting for ${by.map((b) => `${b.id}: ${itemTitle(b)}`).join("; ")}` : "";
  }

  // A row of Next under the pointer puts the item before it; the rest of a section, at its bottom.
  function dropAt(x: number, y: number, id: number) {
    const el = document.elementFromPoint(x, y);
    const li = el?.closest<HTMLElement>("li.queue-item[data-to]");
    if (li) return { id, before: Number(li.dataset.id), to: li.dataset.to! };
    const sec = el?.closest<HTMLElement>(".queue-section[data-to]");
    return sec ? { id, before: null, to: sec.dataset.to! } : { id, before: null, to: "" };
  }
  // Pointer capture stops the browser scrolling the pane, so scroll it here, faster the nearer the edge.
  function scrollEdge() {
    const e = edge.current;
    const start = dragStart.current;
    const r = e.el.getBoundingClientRect();
    const close = (d: number) => Math.min(40, Math.max(0, 40 - d)); // 0 at 40 px from the edge, 40 at it or past it
    const near = close(r.bottom - e.y) - close(e.y - r.top);
    if (!start || !near) return (e.frame = 0);
    const before = e.el.scrollTop;
    e.el.scrollTop += (near / 40) * 15;
    if (e.el.scrollTop === before) return (e.frame = 0);
    setDrag(dropAt(e.x, Math.min(Math.max(e.y, r.top + 1), r.bottom - 1), start.id));
    e.frame = requestAnimationFrame(scrollEdge);
  }
  function endDrag() {
    cancelAnimationFrame(edge.current.frame);
    edge.current.frame = 0;
    dragStart.current = null;
    setDrag(null);
  }

  function row(item: QueueItem, section: QueueItem[], n: number, to?: string) {
    // A triaging item moves too: it still holds every item below it from agents wherever it lands. So does a failed one.
    const canMove = item.state === "queued" || item.state === "triaging" || item.state === "failed";
    const movable = !phone && canMove;
    const into = !hasWorker(item);
    const blocked = item.state === "queued" ? blockers(item) : "";
    const openPr = () => {
      if (item.pr_folder && !isRemote) onPr(item.pr_number!, item.pr_folder);
      else if (item.pr_url) invoke("open_url", { url: item.pr_url }).catch(() => {});
    };
    // A click on the card: a working item shows its pull request, or its agent until it has one; any other item its brief.
    const show = () => (!hasWorker(item) ? onOpen(item.id, true) : item.pr_number ? openPr() : onOpen(item.id));
    const state = (
      <div className="queue-state">
        {(item.agent_asking || item.state === "clarify") && <Dot kind="asking" />}
        {unread.has(unreadKey.item(item.id)) && <Dot kind="unread" />}
        {item.waiting && <SadPanda reason={item.waiting} />}
        T{item.id}{" "}
        {item.state === "triaging" && <span className="spinner" aria-hidden="true" />}
        {item.state === "queued" && held !== item.id && item.wait ? `Paused for analysis for ${item.wait} s` : QUEUE_LABEL[item.state]}
        {item.state === "queued" && held === item.id && ": held while selected"}
        {item.state === "triaging" && item.step && <span className="queue-step">: {item.step}</span>}
        {item.category && <span className={`queue-kind kind-${item.category}`}>{CATEGORY_LABEL[item.category]}</span>}
        {item.overnight && <span className="queue-kind kind-overnight">Overnight</span>}
      </div>
    );
    const className = `queue-item ${item.state}${item.model === "fable" ? " fable" : ""}${held === item.id ? " held" : item.state === "queued" && item.wait ? " delayed" : ""}${movable ? " movable" : ""}${drag?.id === item.id ? " dragging" : ""}${drag && drag.id !== item.id && drag.before === item.id ? " drop" : ""}${open === item.id ? " open" : ""}`;
    // A tile: the title only; the hover text and the brief carry the rest.
    if (grid)
      return (
        <li
          key={item.id}
          className={className}
          data-id={item.id}
          data-to={into ? to : undefined}
          data-movable={movable || undefined}
          title={[`T${item.id}`, (item.agent_asking || item.state === "clarify") && DOT_LABELS.asking, unread.has(unreadKey.item(item.id)) && "Unread", QUEUE_LABEL[item.state], item.category && CATEGORY_LABEL[item.category], item.model, item.persona, item.size].filter(Boolean).join(", ")}
          onClick={show}
        >
          {(item.agent_asking || item.state === "clarify") && <Dot kind="asking" />}
          {unread.has(unreadKey.item(item.id)) && <Dot kind="unread" />}
          {item.waiting && <SadPanda reason={item.waiting} />}
          {itemTitle(item)}
        </li>
      );
    return (
      <li
        key={item.id}
        className={className}
        data-id={item.id}
        data-to={into ? to : undefined}
        data-movable={movable || undefined}
        onClick={(e) => {
          if (item.state !== "queued") return;
          // On the phone a second tap releases; taps on the row's buttons and links do not count.
          const release = phone && !(e.target as Element).closest("button, a");
          setHeld((h) => (release && h === item.id ? null : item.id));
        }}
      >
        {hasWorker(item) ? (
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
            <span className="queue-badges">
              <button className="queue-brief" onClick={() => onOpen(item.id, true)}>
                Brief
              </button>
              <button className="queue-brief" onClick={() => onOpen(item.id)}>
                Agent
              </button>
              {item.pr_number && (
                <button className="queue-brief" onClick={openPr}>
                  PR #{item.pr_number}
                </button>
              )}
            </span>
          </div>
        ) : item.state === "queued" || item.state === "hold" ? (
          <div className="queue-meta">
            <span className="queue-lead">
              {state}
              <ItemBadges item={item} personas={personas} call={call}>
                {blocked && (
                  <span className="queue-blocked" title={blocked} aria-label={blocked} role="img">
                    ⏳
                  </span>
                )}
              </ItemBadges>
            </span>
            <button className="queue-brief" onClick={() => onOpen(item.id, true)}>
              Brief
            </button>
          </div>
        ) : (
          state
        )}
        <button
          className="queue-title"
          onClick={show}
          title={!hasWorker(item) ? "Show the brief" : item.pr_number ? "Show the pull request" : "Show the agent"}
        >
          {/* Only Fable conversations get `harness queue cleanup`, the one way an item gets added_by. */}
          {(() => {
            const verdict = verdicts.find((v) => v.yes && v.number === item.pr_number && v.folder === item.pr_folder);
            const why = [item.added_by && "Added by Fable", verdict && `Would merge by itself: ${verdict.reason}`].filter(Boolean).join(". ");
            return why && <RobotHead title={why} />;
          })()}
          {itemTitle(item)}
        </button>
        {item.state === "failed" && (
          <>
            {item.error && <p className="error">{item.error}</p>}
            <div className="queue-actions">
              <button onClick={() => call("retry_queue_item", { id: item.id })}>Retry</button>
              <button onClick={() => onDelete(item)}>Delete</button>
            </div>
          </>
        )}
        {item.state === "proposed" && (
          <div className="queue-actions">
            <button onClick={() => call("confirm_queue_item", { id: item.id })}>Add</button>
            <button onClick={() => call("delete_queue_item", { id: item.id })}>Discard</button>
          </div>
        )}
        {(item.state === "work_failed" || item.state === "stopped") && (
          <>
            {item.error && item.state === "work_failed" && <p className="error">{item.error}</p>}
            <div className="queue-actions">
              <button onClick={() => call("retry_work", { id: item.id })}>Retry</button>
              <button onClick={() => onDelete(item)}>Delete</button>
            </div>
          </>
        )}
        {phone && canMove && (
          <div className="queue-actions">
            <button disabled={n === 0} onClick={() => move(item.id, section[0].id)}>
              Move to top
            </button>
            <button disabled={n === section.length - 1} onClick={() => move(item.id, null)}>
              Move to bottom
            </button>
          </div>
        )}
      </li>
    );
  }

  // An overnight item that has started has a worker, so it is under Working.
  const clarify = items.filter((i) => i.state === "clarify");
  const review = items.filter((i) => i.state === "review");
  const waiting = (i: QueueItem) => !hasWorker(i) && i.state !== "review" && i.state !== "clarify";
  const overnight = items.filter((i) => i.overnight && waiting(i));
  const next = items.filter((i) => !i.overnight && waiting(i));
  // A section's heading, coloured by its class; while Archive is open, the only thing the section shows,
  // and a button that closes Archive.
  const heading = (label: string, dot: "clarify" | "working" | "review" | "unread") => (
    <h3 className={`queue-heading-${dot}`}>{archive ? <button onClick={() => setArchive(false)}>{label}</button> : label}</h3>
  );
  // A section's content, folded away under its heading while Archive is open.
  const fold = (content: ReactNode, open = !archive) => (
    <div className="slide queue-fold" data-open={open} inert={!open}>
      <div>{content}</div>
    </div>
  );
  const list = (section: QueueItem[], to?: string) => fold(<ol className="list">{section.map((i, n) => row(i, section, n, to))}</ol>);

  return (
    <aside
      id="queue"
      ref={listEl}
      className={["queue", archive && "archive-open", grid && "grid", grid && fit && "fit", grid && width !== null && width < QUEUE_BREAKS.oneCol && "one-col"].filter(Boolean).join(" ")}
      aria-label={`Queue of ${name}`}
      tabIndex={-1}
      // Pointer events, not HTML drag and drop: Tauri's window takes drag events for dropped files. Mouse only.
      onPointerDown={(e) => {
        const li = (e.target as Element).closest<HTMLElement>("li.queue-item[data-movable]");
        if (e.button === 0 && e.pointerType === "mouse" && li && !(e.target as Element).closest("select, input, a"))
          dragStart.current = { id: Number(li.dataset.id), x: e.clientX, y: e.clientY };
      }}
      onPointerMove={(e) => {
        const start = dragStart.current;
        if (start && !(e.buttons & 1)) return endDrag(); // released outside the queue before the drag began
        if (!start || (!drag && Math.abs(e.clientX - start.x) < 5 && Math.abs(e.clientY - start.y) < 5)) return;
        if (!drag) e.currentTarget.setPointerCapture(e.pointerId);
        setDrag(dropAt(e.clientX, e.clientY, start.id));
        Object.assign(edge.current, { el: e.currentTarget, x: e.clientX, y: e.clientY });
        if (!edge.current.frame) edge.current.frame = requestAnimationFrame(scrollEdge);
      }}
      onPointerUp={() => {
        dragged.current = !!drag;
        setTimeout(() => (dragged.current = false));
        // A failed item has no brief to start: dropping it on Working does nothing.
        if (drag?.to === "working") {
          if (items.find((i) => i.id === drag.id)?.state !== "failed") call("start_queue_item", { id: drag.id });
        }
        else if (drag?.to) {
          // Dropping into Overnight marks the item overnight; dropping it from there into Next unmarks it.
          const was = items.find((i) => i.id === drag.id)?.overnight;
          if (drag.to === "overnight" && !was) call("set_queue_item_overnight", { id: drag.id, on: true });
          if (drag.to === "next" && was) call("set_queue_item_overnight", { id: drag.id, on: false });
          if (drag.before !== drag.id) move(drag.id, drag.before);
        }
        endDrag();
      }}
      onPointerCancel={endDrag}
      // The click that ends a drag does not open the item.
      onClickCapture={(e) => {
        if (dragged.current) e.stopPropagation();
      }}
    >
      <div className="queue-head">
        <h2>Queue</h2>
        <button className="queue-new" title="Add an item to the project's queue." onClick={onNewItem}>
          New item
        </button>
        <span className="queue-badges">
          <span className="queue-view">
            <button aria-label="List view" aria-pressed={!(gridOn || fit)} onClick={() => (setGridOn(false), setArchive(false))}>
              <ListIcon />
            </button>
            <button aria-label="Grid view" aria-pressed={gridOn || fit} onClick={() => (setGridOn(true), setArchive(false))}>
              <GridIcon />
            </button>
          </span>
          <button
            className="queue-brief"
            aria-label={paused ? "Resume the queue" : "Pause the queue"}
            title={paused ? "Resume the queue" : "Pause the queue"}
            aria-pressed={paused}
            onClick={() => call("set_queue_paused", { project, on: !paused })}
          >
            {paused ? <PlayIcon /> : <PauseIcon />}
          </button>
        </span>
      </div>
      {paused && <p className="muted queue-ahead">Paused: no new item starts. Items already working carry on.</p>}
      {!paused && ahead && (
        <p className="muted queue-ahead">
          Waiting for {ahead[0]}: {plural(ahead[1], "item", "items")} ahead
        </p>
      )}
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      {review.length > 0 && (
        <section className="queue-section">
          {heading("Review", "review")}
          {list(review)}
        </section>
      )}
      <section className={drag?.to === "working" ? "queue-section drop" : "queue-section"} data-to="working">
        <div className="queue-section-head">
          {heading("Working", "working")}
          {limit && !archive && (
            <select aria-label="Items worked on at a time" title="Items worked on at a time" value={limit[0]} onChange={(e) => call("set_queue_working_limit", { n: Number(e.target.value) })}>
              {Array.from({ length: limit[1] + 1 }, (_, n) => (
                <option key={n} value={n}>
                  {n}
                </option>
              ))}
            </select>
          )}
        </div>
        {working.length > 0 && list(working)}
      </section>
      <section className={drag?.to === "next" && drag.before === null ? "queue-section drop" : "queue-section"} data-to="next">
        {heading("Next", "unread")}
        {next.length ? list(next, "next") : fold(<p className="muted queue-empty">Nothing here.</p>)}
      </section>
      {clarify.length > 0 && (
        <section className="queue-section">
          {heading("Clarify", "clarify")}
          {list(clarify)}
        </section>
      )}
      <section className={drag?.to === "overnight" && drag.before === null ? "queue-section drop" : "queue-section"} data-to="overnight">
        {heading("Overnight", "unread")}
        {overnight.length ? list(overnight, "overnight") : fold(<p className="muted queue-empty">Nothing here.</p>)}
      </section>
      <section className="queue-section queue-archive">
        <h3>
          <button aria-expanded={archive} onClick={() => setArchive((a) => !a)}>
            Archive
          </button>
        </h3>
        {/* Mounted when first opened, so the archive is fetched only then. */}
        {fold(archiveMounted && <QueueArchive project={project} target={target} onTargetShown={onTargetShown} />, archive)}
      </section>
    </aside>
  );
}

// Archived items by group, in the order of each group's newest item; the group's first item leads it.
function archiveGroups(items: ArchivedItem[]) {
  const groups = new Map<number, ArchivedItem[]>();
  for (const i of items) {
    const g = i.group_id ?? i.id;
    groups.set(g, [...(groups.get(g) ?? []), i]);
  }
  return [...groups.values()].map((g) => g.sort((a, b) => a.id - b.id));
}

// How often the project's archived items called each tool (Bash by program), narrowed by mode, model and dates.
function ToolCounts({ project, models }: { project: string; models: string[] }) {
  const [mode, setMode] = useState("");
  const [model, setModel] = useState("");
  const [from, setFrom] = useState("");
  const [to, setTo] = useState("");
  const [rows, setRows] = useState<ToolCount[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    const or = (v: string) => v || null;
    invoke<ToolCount[]>("queue_tool_counts", { project, mode: or(mode), model: or(model), from: or(from), to: or(to) }).then(
      (r) => live && (setRows(r), setError(null)),
      (e) => live && setError(String(e)),
    );
    return () => void (live = false);
  }, [project, mode, model, from, to]);
  return (
    <details className="queue-archive-tools">
      <summary>Tool calls</summary>
      <div className="queue-archive-filters">
        <select aria-label="Mode" value={mode} onChange={(e) => setMode(e.target.value)}>
          <option value="">Any mode</option>
          <option value="production">Production</option>
          <option value="prototype">Prototype</option>
        </select>
        <select aria-label="Model" value={model} onChange={(e) => setModel(e.target.value)}>
          <option value="">Any model</option>
          {models.map((m) => (
            <option key={m}>{m}</option>
          ))}
        </select>
        <input type="date" aria-label="Archived from" value={from} onChange={(e) => setFrom(e.target.value)} />
        <input type="date" aria-label="Archived until" value={to} onChange={(e) => setTo(e.target.value)} />
      </div>
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      {rows?.length === 0 && <p className="muted">No tool calls recorded.</p>}
      {!!rows?.length && (
        <table>
          <thead>
            <tr>
              <th>Tool</th>
              <th>Calls</th>
              <th>Items</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((r) => (
              <tr key={`${r.tool} ${r.program}`}>
                <td>{r.program ? `${r.tool}: ${r.program}` : r.tool}</td>
                <td>{r.calls}</td>
                <td>{r.items}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </details>
  );
}

// The project's archived items and conversations, newest first: what each was, how it ended, and its report.
function QueueArchive({ project, target, onTargetShown }: { project: string; target: ArchiveTarget | null; onTargetShown: () => void }) {
  const [deleted, setDeleted] = useState(!!target?.deleted);
  const [items, setItems] = useState<ArchivedItem[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const list = useRef<HTMLOListElement>(null);
  // A discarded target is listed only with discarded items shown.
  useEffect(() => void (target?.deleted && setDeleted(true)), [target]);
  useEffect(() => {
    const row = target && list.current?.querySelector<HTMLDetailsElement>(`details[data-id="${target.id}"]`);
    if (!row) return;
    row.open = true;
    // Scroll once the archive has finished opening, so the row is centred where it comes to rest.
    const opening = (row.closest(".queue")?.getAnimations({ subtree: true }) ?? []).filter((a) => a instanceof CSSTransition);
    Promise.allSettled(opening.map((a) => a.finished)).then(() => row.scrollIntoView({ block: "center" }));
    onTargetShown();
  }, [items, target]);
  useEffect(() => {
    let live = true;
    invoke<ArchivedItem[]>("list_archived_queue", { project, deleted }).then(
      (r) => live && (setItems(r), setError(null)),
      (e) => live && setError(String(e)),
    );
    return () => void (live = false);
  }, [project, deleted]);
  return (
    <>
      <label className="queue-archive-deleted">
        <input type="checkbox" checked={deleted} onChange={(e) => setDeleted(e.target.checked)} /> Show discarded items
      </label>
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      {items?.length === 0 && <p className="muted queue-empty">Nothing archived yet.</p>}
      {!!items?.length && <ToolCounts project={project} models={[...new Set(items.flatMap((i) => i.usage.models))].sort()} />}
      <ol className="list" ref={list}>
        {items &&
          archiveGroups(items).map(([head, ...rest]) => {
            const spawned = head.spawned ?? {};
            return (
              <li key={head.id} className="queue-archive-item">
                <ArchiveRow i={head} className="queue-item archived" />
                {rest.length > 0 && (
                  <>
                    <p className="muted queue-archive-group">
                      Group of {rest.length + 1}: spawned {spawned.before_pr ?? 0} before the pull request and {spawned.follow_up ?? 0} after it ·{" "}
                      {head.group_times_line}
                      {head.group_usage_line && <> · {head.group_usage_line}</>}
                    </p>
                    <ol className="list queue-archive-spawned">
                      {rest.map((i) => (
                        <li key={i.id} className="queue-archive-item">
                          <ArchiveRow i={i} className="queue-item archived" />
                        </li>
                      ))}
                    </ol>
                  </>
                )}
              </li>
            );
          })}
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

// An item in the middle pane: Request changes, Archive and Delete, then what the user wrote, then the brief.
function BriefView({
  item,
  error,
  personas,
  projects,
  call,
  onDelete,
  onArchive,
  onMoved,
  onPr,
  onClarify,
}: {
  item: QueueItem;
  error: string | null;
  personas: Persona[] | null;
  projects: Project[];
  call: QueueCall;
  onDelete: () => void;
  onArchive: () => void;
  onMoved: () => void;
  onPr: (number: number, cwd: string) => void;
  // Opens the conversation that answers a clarify item's questions, or settles a brief a worker found wrong.
  onClarify: () => void;
}) {
  const [brief, setBrief] = useState<string | null>(null);
  const [note, setNote] = useDraft(item.project_id, `brief:${item.id}`);
  const [sending, setSending] = useState(false);
  useEffect(() => {
    let live = true;
    invoke<string>("queue_brief", { id: item.id }).then((b) => live && setBrief(b), (e) => live && setBrief(`The brief could not be read: ${String(e)}`));
    return () => void (live = false);
  }, [item.id, item.updated_at]);
  const send = async () => {
    if (!note.trim() || sending) return;
    setSending(true);
    if (await call("revise_queue_item", { id: item.id, note: note.trim() })) setNote("");
    setSending(false);
  };

  return (
    <div className="brief">
      <h2>{itemTitle(item)}</h2>
      <p className={`queue-state ${item.state}`}>
        {item.state === "triaging" && <span className="spinner" aria-hidden="true" />}
        {QUEUE_LABEL[item.state]}
        {item.state === "triaging" && item.step && `: ${item.step}`}
        {item.category && <span className={`queue-kind kind-${item.category}`}>{CATEGORY_LABEL[item.category]}</span>}
        {item.overnight && <span className="queue-kind kind-overnight">Overnight</span>}
      </p>
      {(item.state === "queued" || item.state === "hold") && <ItemBadges item={item} personas={personas} call={call} />}
      {(item.state === "checks" || item.state === "review") && item.pr_number && <QueuePrLink item={item} onPr={onPr} />}
      {item.error && (item.state === "failed" || item.state === "work_failed") && <p className="error">{item.error}</p>}
      <div className="brief-actions">
        {item.state === "queued" && <button className="primary" onClick={() => call("hold_queue_item", { id: item.id })}>Request changes</button>}
        {item.state === "queued" && (
          <button aria-pressed={item.overnight} onClick={() => call("set_queue_item_overnight", { id: item.id, on: !item.overnight })}>
            {item.overnight ? "Overnight: starts after 3 am when the queues are empty" : "Overnight"}
          </button>
        )}
        {item.state === "hold" && (
          <>
            <button disabled={sending} onClick={() => (setNote(""), call("unhold_queue_item", { id: item.id }))}>
              Cancel
            </button>
            <button
              disabled={!note.trim() || sending}
              onClick={send}
            >
              {sending ? "Sending…" : "Send"}
            </button>
          </>
        )}
        {(item.state === "queued" || item.state === "hold") && (
          <button onClick={() => call("start_queue_item_now", { id: item.id })}>Do it now</button>
        )}
        {(item.state === "queued" || item.state === "hold") && (
          <select
            aria-label="Move to project"
            value=""
            onChange={async (e) => (await call("move_queue_item_to_project", { id: item.id, project: e.target.value })) && onMoved()}
          >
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
        )}
        {item.state === "clarify" && (
          <button className="primary" onClick={onClarify}>
            {item.clarify.length > 0 ? "Answer the questions" : "Talk about it"}
          </button>
        )}
        {item.state === "proposed" && (
          <button className="primary" onClick={() => call("confirm_queue_item", { id: item.id })}>
            Add
          </button>
        )}
        {item.state === "failed" && <button onClick={() => call("retry_queue_item", { id: item.id })}>Retry</button>}
        {(item.state === "work_failed" || item.state === "stopped") && <button onClick={() => call("retry_work", { id: item.id })}>Retry</button>}
        <button onClick={onArchive}>Archive</button>
        <button className="close" onClick={onDelete}>Delete</button>
      </div>
      {item.state === "hold" && (
        <div className="brief-change">
          <label htmlFor="brief-note">What should change?</label>
          <textarea id="brief-note" value={note} autoFocus readOnly={sending} onChange={(e) => setNote(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter" && (e.metaKey || e.ctrlKey) && !e.nativeEvent.isComposing) {
                e.preventDefault();
                send();
              }
            }}
          />
        </div>
      )}
      {item.state === "clarify" && item.clarify.length === 0 && (
        <>
          <h3>The brief was wrong</h3>
          <p className="muted">A worker found that this brief cannot be done as written; its report is below. Nothing starts until a conversation with you settles what to do and sends it back to triage.</p>
        </>
      )}
      {item.state === "clarify" && item.clarify.length > 0 && (
        <>
          <h3>Questions for you</h3>
          <p className="muted">The triager found this item unclear. Nothing starts until a conversation with you answers these and sends it back to triage.</p>
          <ol>
            {item.clarify.map((q) => (
              <li key={q}>{q}</li>
            ))}
          </ol>
        </>
      )}
      <ItemHistory item={item} />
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
      <h3>Brief</h3>
      {(item.state === "triaging" || item.state === "proposed") && !item.description ? (
        <p className="muted">Not written yet.</p>
      ) : (
        <>
          {item.model_reason && <p className="muted">Model: {item.model_reason}</p>}
          {brief ? <Markdown text={brief} /> : <p className="muted">No brief.</p>}
        </>
      )}
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
    </div>
  );
}

export { ArchiveItemDialog, BriefView, DeleteItemDialog, Dot, itemRank, NewItemDialog, QueueColumn, RobotHead, TALK_HINT };
