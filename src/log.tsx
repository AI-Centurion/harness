import { memo, useEffect, useLayoutEffect, useMemo, useRef, useState, type KeyboardEvent, type PointerEvent, type ReactNode } from "react";
import { invoke, poll, UNREACHABLE } from "./transport";
import { type AccountKind, type Asked, confirmCold, onDesktop, useDraft, useSavedScroll } from "./util";
import { AddImageButton, ImageField, useImages, withImages } from "./images";
import { AttachmentImage, CopyBox, Markdown, splitImages } from "./markdown";
import { AskCard } from "./ask";
import { DiffBody, type DiffLine } from "./diff";
import { AgentIcon, ConversationIcon } from "./icons";
import { isReadOnly, useMe } from "./sharing";
import { ReadOnlyNote } from "./readonly";
import { MicButton, useDictation } from "./dictation";
import { logKey, useShowPane } from "./chat";
import { appendPage, type LoadedLog, type LogPage, openLog, prependPage, shownEntries } from "./logPage";

// The agent a LogView shows: a queue worker, or the assistant.
type LogAgent = {
  name: string;
  // Its own name, as pesky-lory; none for an agent without one.
  agentName?: string | null;
  working: boolean;
  // The model of its last assistant turn, and the tokens that turn sent; null with no transcript.
  model?: string | null;
  tokens?: number | null;
  // The size of its context window in tokens, as Claude Code last reported it; null while not known.
  contextWindow?: number | null;
  // The agent's own tmux pane (`%<number>`) while tmux lists it, where the message field types; null otherwise.
  pane?: string | null;
  persona?: string | null;
  asked?: Asked | null;
};

// One piece of an agent's log, as `transcript_log` returns it.
export type Entry = { key: string; time: string | null } & (
  // `auto`: Harness wrote it (a queue instruction, a nudge), not the user.
  | { kind: "task" | "message"; text: string; auto?: boolean }
  | { kind: "text"; text: string }
  | { kind: "tool"; name: string; arg: string; diff?: Hunk[]; result?: string }
  | { kind: "answered"; questions: { header: string; question: string; answer: string }[] }
  | { kind: "interrupted" }
  // Claude Code compacted the conversation here: the agent goes on from a summary of the rows above.
  | { kind: "compacted" }
);

// Claude Code's `structuredPatch` hunk; the fallback built from an Edit's arguments has no line numbers.
type Hunk = { oldStart?: number; oldLines?: number; newStart?: number; newLines?: number; lines: string[] };

// shortcut: a diff in the log draws its first 200 lines only, so a Write of a big file cannot flood it.
const LOG_DIFF_LINES = 200;

function LogDiff({ path, hunks }: { path: string; hunks: Hunk[] }) {
  const lines = hunks.flatMap((h) => {
    let o = h.oldStart;
    let n = h.newStart;
    const head: DiffLine[] = n === undefined ? [] : [{ kind: "hunk", text: `@@ -${o},${h.oldLines} +${n},${h.newLines} @@` }];
    return head.concat(
      h.lines.map((text): DiffLine => {
        const kind = text[0] === "+" ? "add" : text[0] === "-" ? "del" : "ctx";
        return {
          kind,
          text,
          old: o === undefined || kind === "add" ? undefined : o++,
          new: n === undefined || kind === "del" ? undefined : n++,
        };
      }),
    );
  });
  return (
    <div className="log-diff">
      <DiffBody f={{ path, lines: lines.slice(0, LOG_DIFF_LINES) }} />
      {lines.length > LOG_DIFF_LINES && <div className="log-diff-more">… {lines.length - LOG_DIFF_LINES} more lines</div>}
    </div>
  );
}

const TIMESTAMPS_KEY = "logTimestamps";

// Tool name colour by family; anything else stays muted.
const TOOL_FAMILY: Record<string, string> = {
  Read: "file",
  Edit: "edit", Write: "edit", MultiEdit: "edit", NotebookEdit: "edit",
  Bash: "shell", BashOutput: "shell", KillShell: "shell", Monitor: "shell",
  Grep: "search", Glob: "search", WebSearch: "search", WebFetch: "search", ToolSearch: "search",
  Agent: "agent", Task: "agent", SendMessage: "agent", Skill: "agent", TaskCreate: "agent", TaskUpdate: "agent",
};

// The Assistant's tools by their own names, without the prefix Claude Code gives a tool server's tools.
const toolName = (name: string) => name.replace(/^mcp__harness__/, "");

const LOCKED_MESSAGE = "Answer or dismiss the question above before you continue.";

// A step box's letter: the tool's initial, and E for every kind of edit.
const toolMark = (name: string) => (TOOL_FAMILY[name] === "edit" ? "E" : toolName(name)[0]);

// An entry is a new object only when its row changes (logPage.ts), so a refresh re-parses only those. `newest`: the log's last
// tool call, the only one whose edit shows its diff; earlier edits stay one line. `agentName`: the agent's own name,
// shown above each of its replies when it has one.
const LogEntry = memo(function LogEntry({ e, newest, agentName }: { e: Entry; newest?: boolean; agentName?: string | null }) {
  switch (e.kind) {
    case "task":
    case "message": {
      const { text, images } = splitImages(e.text);
      return (
        <div className={e.auto ? "log-message auto" : "log-message"}>
          <div className="log-from">{e.kind === "task" ? "Task" : "Message"}{e.auto && " from Harness"}</div>
          {text && <Markdown text={text} />}
          {images.length > 0 && <div className="log-images">{images.map((i) => <AttachmentImage key={i} source={i} />)}</div>}
        </div>
      );
    }
    case "text":
      return (
        <div className="log-text">
          {agentName && <div className="log-from">{agentName}</div>}
          <Markdown text={e.text} />
        </div>
      );
    case "tool":
      return (
        <div className="log-tool">
          <span className={`tool-name ${TOOL_FAMILY[e.name] ?? ""}`}>{toolName(e.name)}</span> {e.arg}
          {newest && e.diff && <LogDiff path={e.arg} hunks={e.diff} />}
        </div>
      );
    case "answered":
      return (
        <div className="log-message ask">
          {e.questions.map((q, i) => (
            <fieldset key={i}>
              <legend className="log-from">{q.header || "Question"}</legend>
              <Markdown text={q.question} />
              <p className="ask-answer">Answer: {q.answer}</p>
            </fieldset>
          ))}
        </div>
      );
    case "interrupted":
      return <div className="log-gap">Stopped</div>;
    case "compacted":
      return <div className="log-gap log-compacted">Conversation compacted</div>;
  }
}, (a, b) => a.e === b.e && a.newest === b.newest && a.agentName === b.agentName);

// A research agent's task: the user's question first, then the rest of its brief.
const Question = memo(function Question({ text }: { text: string }) {
  const m = /\n\s*\n/.exec(text);
  const brief = m ? text.slice(m.index + m[0].length) : "";
  return (
    <div className="log-message">
      <Markdown text={m ? text.slice(0, m.index) : text} />
      {brief && (
        <details>
          <summary>Full ticket</summary>
          <Markdown text={brief} />
        </details>
      )}
    </div>
  );
});

function Time({ iso }: { iso: string }) {
  const d = new Date(iso);
  return (
    <time className="log-time" dateTime={iso} title={d.toLocaleString()}>
      {d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", second: "2-digit", hourCycle: "h23" })}
    </time>
  );
}

// An agent's transcript as a log, newest at the bottom, refreshed every second.
// On a touch screen Return adds a line, as in the Conversation box, and the Send button sends.
const touch = matchMedia("(pointer: coarse)").matches;

// Set on focus so it covers every field, including ones added later; no field has to remember the setting.
document.addEventListener(
  "focusin",
  (e) => {
    const t = e.target;
    if (!(t instanceof HTMLTextAreaElement || (t instanceof HTMLInputElement && t.matches(":not([type]), [type=text], [type=search], [type=url], [type=email], [type=password]")))) return;
    t.setAttribute("autocapitalize", "off");
    if (!touch) {
      t.spellcheck = false;
      t.setAttribute("autocorrect", "off");
    }
  },
  true,
);

// `assistant`: the Assistant's page (see AssistantView), a conversation with these parts; the field stays while it has no pane.
type AssistantParts = { intro: ReactNode; notice: ReactNode; bar: ReactNode };

// A log's "Trail" switch, on until turned off, saved in the project's state under `trail:<key>` as useDraft saves
// text. Without a project (the assistant) it is kept in localStorage under the same key.
function useTrail(project: string | null, key: string): [boolean, (on: boolean) => void] {
  const k = `trail:${key}`;
  const [state, setState] = useState(() => ({ k, on: !!project || localStorage.getItem(k) !== "false" }));
  useEffect(() => {
    if (!project) return setState({ k, on: localStorage.getItem(k) !== "false" });
    let live = true;
    invoke<Record<string, unknown>>("get_project_state", { id: project })
      .then((s) => live && setState({ k, on: s[k] !== false }))
      .catch(() => {});
    return () => void (live = false);
  }, [project, k]);
  const set = (on: boolean) => {
    setState({ k, on });
    if (project) invoke("save_project_state", { id: project, state: { [k]: on ? null : false } }).catch(() => {});
    else if (on) localStorage.removeItem(k);
    else localStorage.setItem(k, "false");
  };
  return [state.k === k && state.on, set];
}

// Keys that scroll a focused log.
const SCROLL_KEYS = new Set(["PageUp", "PageDown", "Home", "End", "ArrowUp", "ArrowDown", " "]);
// How long after the user's last wheel, touch or key a scroll still counts as theirs; a key's smooth scroll and a
// trackpad's glide end within it.
const USER_SCROLL_MS = 500;

// Tells the user's scrolls of the log from the page's own. The user scrolls it with a wheel or trackpad, a finger,
// a scrolling key, or by dragging its scrollbar; the page scrolls it as its content or the message box changes height.
// `handlers` go on the log; `byUser` says whether a scroll happening now is the user's.
function useUserScroll() {
  const lastInput = useRef(-Infinity);
  const dragging = useRef(false);
  useEffect(() => {
    const release = () => void (dragging.current = false);
    addEventListener("pointerup", release);
    addEventListener("pointercancel", release);
    return () => {
      removeEventListener("pointerup", release);
      removeEventListener("pointercancel", release);
    };
  }, []);
  const input = () => void (lastInput.current = Date.now());
  return {
    byUser: () => dragging.current || Date.now() - lastInput.current < USER_SCROLL_MS,
    handlers: {
      onWheel: input,
      onTouchMove: input,
      onKeyDown: (e: KeyboardEvent<HTMLDivElement>) => SCROLL_KEYS.has(e.key) && input(),
      // On the log itself, not one of its rows: its scrollbar, held until the button is let go.
      onPointerDown: (e: PointerEvent<HTMLDivElement>) => {
        if (e.target === e.currentTarget) dragging.current = true;
      },
    },
  };
}

const DEEPSEEK_IMAGES = "This conversation runs on DeepSeek, whose model can't read images.";
// Why the agent in `pane` cannot be sent images: it runs on DeepSeek (asked when the pane changes and each minute, as
// Automatic can move it to another account); null on Claude or with no pane.
function useImagesBlocked(pane: string | null | undefined) {
  const [kind, setKind] = useState<AccountKind>("claude");
  useEffect(() => {
    setKind("claude");
    if (!pane) return;
    let live = true;
    const check = () => poll<AccountKind>("agent_account_kind", { pane }).then((k) => live && setKind(k), () => {});
    check();
    const timer = setInterval(check, 60_000);
    return () => {
      live = false;
      clearInterval(timer);
    };
  }, [pane]);
  return kind === "deepseek" ? DEEPSEEK_IMAGES : null;
}

function LogView({
  sessionId,
  transcript,
  agent,
  assistant,
  conversation,
  onTerminal,
  handoff,
  terminal = false,
  onTranscript,
  itemId,
  project = null,
}: {
  sessionId: string;
  transcript: string;
  agent: LogAgent;
  assistant?: AssistantParts;
  conversation?: boolean;
  // Shows the terminal of the agent's tmux pane below the bar, in place of the transcript (`terminal` while shown);
  // `onTranscript` hides it again.
  onTerminal?: (pane: string) => Promise<void>;
  // A queue worker's or conversation's item, how its agent runs now (`json` or `terminal`) and its JSON agent's
  // folder: for moving it into a terminal and back.
  handoff?: { id: number; kind: string | null; folder: string | null };
  terminal?: boolean;
  onTranscript?: () => void;
  // The queue item the agent works on, for the Raw prompt tab; none for other agents.
  itemId?: number;
  // Where the unsent text is saved; none for the assistant.
  project?: string | null;
}) {
  const el = useRef<HTMLDivElement>(null);
  const box = useRef<HTMLTextAreaElement>(null);
  const readOnly = isReadOnly(useMe());
  useShowPane(assistant && !transcript ? null : { kind: assistant ? "assistant" : "log", key: logKey(sessionId, transcript), name: agent.name, pane: agent.pane ?? null });
  const [text, setText] = useDraft(project, `log:${sessionId}`);
  const [sending, setSending] = useState(false);
  const [sendError, setSendError] = useState<string | null>(null);
  // While the Terminal tab moves a background run into a terminal, or another tab moves it back.
  const [switching, setSwitching] = useState(false);
  // Runs in the background, without a terminal; its Terminal tab stops that run and goes on in one (with a handoff).
  const background = !!agent.pane?.startsWith("json:");
  // Runs in a terminal it can leave: the Transcript and Raw prompt tabs close it and go on with the same session in
  // the background.
  const leavesTerminal = handoff?.kind === "terminal" && !!handoff.folder && !!agent.pane && !background;
  // Position in the sent messages while Up/Down recalls them (null = not recalling) and the draft to return to.
  const recall = useRef<number | null>(null);
  const draft = useRef("");
  const pictures = useImages(box, project, `log:${sessionId}`, useImagesBlocked(agent.pane));
  const dictation = useDictation(box, text, setText, setSendError, sessionId);
  const [loaded, setLoaded] = useState<LoadedLog | null>(null);
  const log = useMemo(() => loaded && shownEntries(loaded), [loaded]);
  const [error, setError] = useState<string | null>(null);
  // The key of the log's last entry when Escape stopped the agent ("" for none): hides the spinner until a message is
  // sent after it.
  const [stopped, setStopped] = useState<string | null>(null);
  // shortcut: same localStorage store as the selection.
  const [times, setTimes] = useState<boolean>(() => JSON.parse(localStorage.getItem(TIMESTAMPS_KEY) ?? "false"));
  const [trail, setTrail] = useTrail(project, `log:${sessionId}`);
  const [tab, setTab] = useState<"transcript" | "raw">("transcript");
  const shown = terminal ? "terminal" : tab;
  const [raw, setRaw] = useState<string | null>(null);
  const [rawError, setRawError] = useState<string | null>(null);
  useEffect(() => {
    if (shown !== "raw" || itemId === undefined) return;
    setRawError(null);
    invoke<string>("raw_prompt", { itemId }).then(setRaw, (e) => setRawError(String(e)));
  }, [shown, itemId]);
  const pick = (t: "transcript" | "raw") => {
    const show = () => {
      setTab(t);
      onTranscript?.();
    };
    if (!leavesTerminal || !handoff) return show();
    setSwitching(true);
    invoke("back_to_json", { id: handoff.id })
      .then(show)
      .catch((e) => setSendError(String(e)))
      .finally(() => setSwitching(false));
  };
  const openTerminal = () => {
    if (!agent.pane || !onTerminal) return;
    if (!background) return void onTerminal(agent.pane).catch((e) => setSendError(String(e)));
    if (!handoff) return;
    setSwitching(true);
    invoke<string>("open_in_terminal", { id: handoff.id })
      .then(onTerminal)
      .catch((e) => setSendError(String(e)))
      .finally(() => setSwitching(false));
  };
  const leave = leavesTerminal ? "Close its terminal and go on with the same session in the background" : undefined;
  const tabs = [
    { id: "transcript", label: "Transcript", run: () => pick("transcript"), disabled: switching, title: leave },
    {
      id: "terminal",
      label: "Terminal",
      run: openTerminal,
      disabled: switching || !(agent.pane && (!background || handoff)),
      title: !agent.pane ? "This agent has no tmux pane" : !background ? undefined : handoff ? "Stop the background run and go on in a terminal" : "This agent runs without a terminal",
    },
    ...(itemId === undefined ? [] : [{ id: "raw", label: "Raw prompt", run: () => pick("raw"), disabled: switching, title: leave }]),
  ];
  // The share of its context window the agent's context holds, as Claude Code's status line shows it.
  const used = agent.tokens != null && agent.contextWindow ? Math.min(1, agent.tokens / agent.contextWindow) : null;

  useEffect(() => {
    // The Assistant before its first message: no transcript yet.
    if (!transcript) {
      setLoaded(null);
      return;
    }
    const source = logKey(sessionId, transcript);
    let stopped = false;
    // Where the last read ended; null until the log is opened.
    let end: number | null = null;
    let reading = false;
    const load = () => {
      if (reading) return;
      reading = true;
      const after = end;
      // The pane shows a call running seconds before Claude Code writes it to the transcript.
      poll<LogPage>("transcript_log", { sessionId, transcript, pane: agent.pane ?? null, ...(after === null ? {} : { after }) })
        .then(
          (page) => {
            if (stopped) return;
            end = page.end;
            // A page that does not start where the last ended opened the transcript again, as one written over.
            setLoaded((old) => (old?.source === source && page.start === after ? appendPage(old, page) : openLog(source, page)));
            setError(null);
          },
          // As usePoll: the phone keeps the last log while the Mac cannot be reached.
          (e) => !stopped && e !== UNREACHABLE && setError(String(e)),
        )
        .finally(() => (reading = false));
    };
    load();
    const timer = setInterval(load, 1000);
    return () => {
      stopped = true;
      clearInterval(timer);
    };
  }, [sessionId, transcript, agent.pane]);

  // A research agent's first row is its question, once the log reaches the transcript's start.
  const atStart = loaded?.start === 0;
  const research = agent.name.startsWith("research-") || !!assistant || !!conversation;
  // A conversation is always passed working: derive it from the log: working until the agent's text arrives.
  const last = log?.[log.length - 1]?.kind;
  const working =
    (conversation ? last !== undefined && last !== "text" && last !== "interrupted" : agent.working) &&
    (stopped === null || !!log?.slice(log.findIndex((e) => e.key === stopped) + 1).some((e) => e.kind === "message"));
  // What was sent to the agent, oldest first, for Up/Down and for Escape to put back.
  const sentMessages = () => (log ?? []).flatMap((x) => (x.kind === "task" || x.kind === "message" ? [x.text] : []));
  const who = assistant ? "Meta" : "the agent";
  // Trailing on: each run of tool calls between other rows is one line of boxes; while the agent works, the newest call
  // of the log's last run is also written out under its boxes.
  const items: (Entry | Extract<Entry, { kind: "tool" }>[])[] = [];
  for (const e of log ?? []) {
    const last = items[items.length - 1];
    if (trail && e.kind === "tool" && Array.isArray(last)) last.push(e);
    else items.push(trail && e.kind === "tool" ? [e] : e);
  }
  const newestTool = log?.filter((e) => e.kind === "tool").pop()?.key;
  const tail = items[items.length - 1];
  if (working && Array.isArray(tail)) items.push(tail.pop()!);

  // Follow new lines unless the reader has scrolled up.
  const atBottom = useRef(true);
  const rows = useRef<HTMLDivElement>(null);
  const userScroll = useUserScroll();
  // A log scrolled up comes back at the same place after a reload; one at its end goes on following it.
  useSavedScroll(el, `logScroll:${sessionId}`, log !== null, atBottom);
  useEffect(() => {
    if (atBottom.current && el.current) el.current.scrollTop = el.current.scrollHeight;
  }, [log]);
  // The log's top loads the page before it. Its height and scroll before the earlier rows go in, so they go in above
  // what the reader sees.
  const older = useRef<{ height: number; top: number } | null>(null);
  const loadingOlder = useRef(false);
  const loadOlder = () => {
    const p = el.current;
    if (!loaded?.start || !p || loadingOlder.current) return;
    loadingOlder.current = true;
    const { source, start } = loaded;
    poll<LogPage>("transcript_log", { sessionId, transcript, before: start })
      .then(
        (page) =>
          setLoaded((old) => {
            // Another transcript, or the same opened again, since.
            if (old?.source !== source || old.start !== start) return old;
            older.current = { height: p.scrollHeight, top: p.scrollTop };
            return prependPage(old, page);
          }),
        (e) => e !== UNREACHABLE && setError(String(e)),
      )
      .finally(() => (loadingOlder.current = false));
  };
  useLayoutEffect(() => {
    const p = el.current;
    if (older.current && p) p.scrollTop = older.current.top + p.scrollHeight - older.current.height;
    older.current = null;
    // Rows too few to scroll give no top to reach: load the page before them now.
    if (p?.clientHeight && p.scrollHeight <= p.clientHeight) loadOlder();
  }, [loaded]);
  // The field growing, or a phone's keyboard opening, shortens the log from below: scroll it by as much, so the
  // lines above the field stay where they were, and one at its end stays there. New lines, or a row growing as it
  // draws, make its content taller: one following them is put back at the end.
  useEffect(() => {
    const p = el.current!;
    let last = p.clientHeight;
    const o = new ResizeObserver(() => {
      // Hidden behind another tab: keep the height it had while shown.
      if (!p.clientHeight) return;
      const shrunk = last - p.clientHeight;
      last = p.clientHeight;
      if (atBottom.current) p.scrollTop = p.scrollHeight;
      else if (shrunk > 0) p.scrollTop += shrunk;
    });
    o.observe(p);
    o.observe(rows.current!);
    return () => o.disconnect();
  }, []);
  // One row that grows with its text, up to the max-height in styles.css.
  useEffect(() => {
    const t = box.current;
    if (!t) return;
    // Measuring at one row makes the log taller for a moment, which pulls a log near its end back up; the log is put
    // back where it was before the field takes its height. The scroll this fires is the page's, not the user's, so it
    // does not stop the log following new lines.
    const top = el.current?.scrollTop;
    t.style.height = "auto";
    t.style.height = `${t.scrollHeight + t.offsetHeight - t.clientHeight}px`;
    if (el.current && top !== undefined) el.current.scrollTop = top;
  }, [text, agent.pane]);

  // The box takes focus back when the question closes, so typing carries on.
  const locked = !!agent.asked;
  const wasLocked = useRef(false);
  useEffect(() => {
    if (wasLocked.current && !locked) box.current?.focus();
    wasLocked.current = locked;
  }, [locked]);

  // Showing an agent's transcript puts the cursor in its box on the desktop; a phone would open its keyboard, and a
  // question that is open locks the box until it closes (above).
  useEffect(() => {
    if (shown === "transcript" && onDesktop() && !box.current?.disabled) box.current?.focus();
  }, [sessionId, agent.pane, shown]);

  async function send() {
    const pane = agent.pane;
    if (!pane || (!text.trim() && !pictures.ready) || pictures.uploading || sending) return;
    dictation.cancel();
    setSending(true);
    setSendError(null);
    try {
      // Typed text and Enter would answer the prompt instead.
      if (agent.asked) setSendError(`Not sent: ${who} is waiting for an answer to the question above. Answer it, then send again. Your text is kept.`);
      else if (await invoke<boolean>("pane_prompting", { pane }))
        setSendError(`Not sent: ${who} is asking a question or for permission in its terminal. Answer it there, then send again. Your text is kept.`);
      else if (await confirmCold(pane)) {
        await invoke("send_to_pane", { pane, text: withImages(text, pictures.images) });
        setText("");
        setStopped(null);
        recall.current = null;
        pictures.clear();
        // Sending follows the answer, even from a log scrolled up. Scrolls the page makes after this, as the field
        // shrinks back to one row, are not the user's and leave it following.
        atBottom.current = true;
        if (el.current) el.current.scrollTop = el.current.scrollHeight;
      }
    } catch (e) {
      setSendError(`Not sent: ${String(e)} Your text is kept.`);
    } finally {
      setSending(false);
    }
  }

  // Escape in the log or its message box stops the agent's task, as in its terminal. Dialogs, menus and the
  // full-window image keep their own Escape; an idle Claude Code would take Escape as editing its input.
  function interrupt(e: KeyboardEvent<HTMLDivElement>) {
    const pane = agent.pane;
    if (e.key !== "Escape" || e.defaultPrevented || e.nativeEvent.isComposing || !pane || !working) return;
    if ((e.target as Element).closest("dialog, [role=menu]")) return;
    e.preventDefault();
    setSendError(null);
    setStopped(loaded?.entries[loaded.entries.length - 1]?.key ?? "");
    const message = sentMessages().pop();
    invoke("interrupt_pane", { pane }).then(
      () => {
        // Puts the last message back to edit and resend, unless a draft is there.
        const t = box.current;
        if (!t || t.value || !message) return;
        setText(message);
        recall.current = null;
        t.focus();
        requestAnimationFrame(() => t.setSelectionRange(message.length, message.length));
      },
      (err) => {
        setStopped(null);
        setSendError(`Not stopped: ${String(err)}`);
      },
    );
  }

  return (
    <div
      className="pane"
      onKeyDown={interrupt}
      onClick={(e) => {
        // Not on a control, and not while text is selected, so copying log text still works.
        if (!onDesktop() || !getSelection()?.isCollapsed) return;
        if (!(e.target as HTMLElement).closest("button, a, input, textarea, select, summary, [role=button], [tabindex]")) box.current?.focus();
      }}
    >
      <div className="log-bar">
        {onTerminal && (conversation ? <ConversationIcon /> : <AgentIcon label="Queue worker" />)}
        {agent.persona && <span className="persona">Persona: {agent.persona}</span>}
        {agent.model && <span className="persona">{agent.model.replace(/^claude-/, "")}</span>}
        {agent.tokens != null && (
          <span className="persona" title={used === null ? undefined : `${Math.round(used * 100)}% of its ${Math.round(agent.contextWindow! / 1000)}k context window used`}>
            {Math.round(agent.tokens / 1000)}k
          </span>
        )}
        {assistant?.bar}
        {onTerminal && (
          <>
            <span className="log-tabs" role="tablist" aria-label="Agent view">
              {tabs.map((t) => (
                <button key={t.id} role="tab" aria-selected={shown === t.id} disabled={t.disabled} title={t.title} onClick={t.run}>
                  {t.label}
                </button>
              ))}
            </span>
            {/* The phone's tabs (10-phone.css): the shown tab's name, the others in its drop-down. */}
            <select className="log-tab-menu" aria-label="Agent view" value={shown} disabled={switching} onChange={(e) => tabs.find((t) => t.id === e.target.value)?.run()}>
              {tabs.map((t) => (
                <option key={t.id} value={t.id} disabled={t.disabled && t.id !== shown}>
                  {t.label}
                </option>
              ))}
            </select>
          </>
        )}
      </div>
      {used !== null && (
        <div className="log-context" role="meter" aria-label="Context used" aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(used * 100)}>
          <span style={{ width: `${used * 100}%` }} />
        </div>
      )}
      {shown === "transcript" && (
        <div className="log-toggles">
          <label>
            Timestamps
            <input
              type="checkbox"
              role="switch"
              className="switch"
              checked={times}
              onChange={(e) => {
                setTimes(e.target.checked);
                localStorage.setItem(TIMESTAMPS_KEY, JSON.stringify(e.target.checked));
              }}
            />
          </label>
          <label>
            Trail
            <input type="checkbox" role="switch" className="switch" checked={trail} onChange={(e) => setTrail(e.target.checked)} />
          </label>
        </div>
      )}
      {shown === "raw" && (
        <div className="log raw-prompt" tabIndex={0} aria-label="Raw prompt">
          {rawError ? <p className="error">{rawError}</p> : raw === null ? <p className="muted">Loading…</p> : (
            <CopyBox text={raw}>
              <pre>{raw}</pre>
            </CopyBox>
          )}
        </div>
      )}
      {/* Hidden, not unmounted, behind the other tabs, so the log keeps its place and the box its text. */}
      <div className="pane" hidden={shown !== "transcript"}>
        {error && <p className="error">{error}</p>}
        <div
          ref={el}
          className={times ? "log timed" : "log"}
          tabIndex={0}
          aria-label="Agent transcript"
          {...userScroll.handlers}
          onScroll={(e) => {
            // Reaching the end follows new lines again; only the user scrolling away from it stops that.
            const p = e.currentTarget;
            if (p.scrollHeight - p.scrollTop - p.clientHeight < 8) atBottom.current = true;
            else if (userScroll.byUser()) atBottom.current = false;
            if (p.scrollTop < 8) loadOlder();
          }}
        >
          {/* The content, watched for growing as new lines arrive. */}
          <div ref={rows}>
            {items.length
              ? items.map((e, i) => {
                if (Array.isArray(e))
                  return e.length ? (
                    <div key={e[0].key} className="log-row">
                      <span className="log-steps">
                        <span className="log-steps-label">Tool calls:</span>
                        {e.map((t) => (
                          <span key={t.key} className={`step ${TOOL_FAMILY[t.name] ?? ""}`} title={`${toolName(t.name)} ${t.arg}`}>
                            {toolMark(t.name)}
                          </span>
                        ))}
                      </span>
                    </div>
                  ) : null;
                const copy =
                  e.kind === "interrupted" || e.kind === "compacted" ? null
                  : e.kind === "tool" ? `${toolName(e.name)} ${e.arg}`
                  : e.kind === "answered" ? e.questions.map((q) => `${q.question}\n${q.answer}`).join("\n\n")
                  : e.text;
                return (
                  <div key={e.key} className="log-row">
                    {times && e.time && <Time iso={e.time} />}
                    <CopyBox text={copy}>
                      {research && !assistant && !conversation && i === 0 && atStart && e.kind === "task" ? <Question text={e.text} /> : <LogEntry e={e} newest={e.key === newestTool} agentName={agent.agentName} />}
                    </CopyBox>
                  </div>
                );
              })
              : (assistant?.intro ?? "No messages yet.")}
            {agent.asked && (
              <div className="log-row">
                <AskCard key={agent.asked.time || agent.asked.questions[0]?.question} asked={agent.asked} pane={agent.pane} />
              </div>
            )}
            {working && !agent.asked && (
              <div className="log-row" aria-live="off">
                <span className="spinner" role="img" aria-label="Working" />
              </div>
            )}
          </div>
        </div>
        {assistant?.notice}
        {readOnly ? (
          <ReadOnlyNote />
        ) : agent.pane || assistant ? (
          <div className="log-send">
            {sendError && (
              <p id="log-send-error" className="error" role="alert">
                {sendError}
              </p>
            )}
            {locked && (
              <span id="log-send-locked" hidden>
                {LOCKED_MESSAGE}
              </span>
            )}
            <ImageField state={pictures} disabled={sending || locked} />
            <div className="log-send-row" title={locked ? LOCKED_MESSAGE : undefined}>
              <AddImageButton state={pictures} disabled={sending || locked} />
              <MicButton dictation={dictation} disabled={sending || locked} />
              <textarea
                ref={box}
                rows={1}
                aria-label={`Message to ${agent.name}`}
                aria-describedby={sendError ? "log-send-error" : locked ? "log-send-locked" : undefined}
                placeholder={locked ? "Answer or dismiss the question above to continue" : undefined}
                autoFocus={!!assistant && onDesktop()}
                value={text}
                readOnly={sending}
                disabled={locked}
                onChange={(e) => {
                  recall.current = null;
                  dictation.cancel();
                  setText(e.target.value);
                }}
                onPaste={pictures.onPaste}
                onDragOver={(e) => e.preventDefault()}
                onDrop={pictures.onDrop}
                onKeyDown={(e) => {
                  const up = e.key === "ArrowUp";
                  if ((up || e.key === "ArrowDown") && !e.shiftKey && !e.altKey && !e.ctrlKey && !e.metaKey && !e.nativeEvent.isComposing) {
                    const sent = sentMessages();
                    const at = recall.current;
                    const t = e.currentTarget;
                    const next = up ? (at ?? sent.length) - 1 : at === null ? null : at + 1;
                    const placed = up ? !text.slice(0, t.selectionStart).includes("\n") : !text.slice(t.selectionEnd).includes("\n");
                    if (next !== null && next >= 0 && placed) {
                      e.preventDefault();
                      if (at === null) draft.current = text;
                      recall.current = next < sent.length ? next : null;
                      setText(next < sent.length ? sent[next] : draft.current);
                    }
                  }
                  if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing && (!touch || e.metaKey || e.ctrlKey)) {
                    e.preventDefault();
                    send();
                  }
                }}
              />
              <button className="close" disabled={locked || !agent.pane || (!text.trim() && !pictures.ready) || pictures.uploading || sending} onClick={send}>
                {sending ? "Sending…" : pictures.uploading ? "Uploading…" : "Send"}
              </button>
            </div>
          </div>
        ) : (
          <p className="log-send muted">
            This agent has ended.
          </p>
        )}
      </div>
    </div>
  );
}

// The Assistant's Claude Code session, as `assistant_state` returns it: `pane` is null while a choice shows in its
// terminal, and `transcript` until its first message is written.
type AssistantState = { pane: string | null; transcript: string | null; working: boolean };

// What the Assistant can do, from its tools (src-tauri/src/tools.rs), with instructions it would carry out.
const ASSISTANT_INTRO = (
  <div className="md">
    <p>
      Tell Harness what to do in your own words. It can create, rename and archive projects, add folders and GitHub
      repositories to their project context, make new folders inside the folders location set in Settings, add tasks to a
      project's queue and start conversations.
    </p>
    <p>For example:</p>
    <ul>
      <li>Create a project called Garden and add the repository my-name/garden to it.</li>
      <li>Add a task to Garden: fix the broken sign-in page.</li>
      <li>Make a new folder called taxes for the Taxes project.</li>
    </ul>
  </div>
);

// Meta's state, polled every second once its session exists (`session`); null until the first answer. An error keeps
// the last state, as LogView keeps its last log.
function useAssistantState(session: string | null) {
  const [state, setState] = useState<AssistantState | null>(null);
  useEffect(() => {
    if (!session) return;
    let stopped = false;
    const load = () => poll<AssistantState | null>("assistant_state").then((s) => !stopped && setState(s), () => {});
    load();
    const timer = setInterval(load, 1000);
    return () => {
      stopped = true;
      clearInterval(timer);
    };
  }, [session]);
  return state;
}

// What stands between the user and Meta, under the conversation: its start failing, its start, or a question waiting
// in its terminal. Nothing once it has a pane to type into.
function AssistantNotice({ error, session, state, onRetry, showTerminal }: {
  error: string | null;
  session: string | null;
  state: AssistantState | null;
  onRetry: () => void;
  showTerminal: ReactNode;
}) {
  if (error)
    return (
      <div className="log-send error" role="alert">
        Meta did not start: {error} <button className="close" onClick={onRetry}>Try again</button>
      </div>
    );
  if (!session)
    return (
      <p className="log-send muted" role="status">
        <span className="spinner" aria-hidden="true" /> Starting Meta…
      </p>
    );
  if (!state)
    return (
      <p className="log-send muted" role="status">
        Claude Code is starting. If it asks something first, such as whether to trust its folder or to sign in, answer
        it in the terminal. {showTerminal}
      </p>
    );
  if (!state.pane)
    return (
      <p className="log-send muted" role="status">
        Meta is waiting for an answer in its terminal: it asks before it archives a project, creates a GitHub
        repository or files a feature request, and Claude Code asks its own questions there too. Your message is kept
        until then. {showTerminal}
      </p>
    );
  return null;
}

// Whether Meta runs in a terminal pane, not in the background; its Show terminal button then sits in the bar.
const runsInTerminal = (session: string | null, state: AssistantState | null) =>
  !!session && !!state?.pane && !state.pane.startsWith("json:");

// Meta as LogView shows it: its transcript ("" before its first message), and whether it works.
function buildMetaLog(state: AssistantState | null) {
  const transcript = state?.transcript ?? "";
  return { transcript, agent: { name: "Meta", working: !!state?.working, pane: state?.pane ?? null } };
}

// The Assistant's page: its Claude Code session runs hidden in tmux (`session`, once started) and shows here as a
// conversation. Its terminal (App's SessionTerminal) is shown only to answer a question there; the conversation
// stays mounted meanwhile, so typed text is kept.
function AssistantView({ session, error, onRetry, terminal, onTerminal }: {
  session: string | null;
  error: string | null;
  onRetry: () => void;
  terminal: boolean;
  onTerminal: (shown: boolean) => void;
}) {
  const el = useRef<HTMLDivElement>(null);
  const state = useAssistantState(session);
  useEffect(() => {
    if (!terminal) el.current?.querySelector("textarea")?.focus();
  }, [terminal]);

  const showTerminal = <button className="close" onClick={() => onTerminal(true)}>Show terminal</button>;
  const notice = <AssistantNotice error={error} session={session} state={state} onRetry={onRetry} showTerminal={showTerminal} />;
  const { transcript, agent } = buildMetaLog(state);

  return (
    <>
      {terminal && (
        <div className="log-bar">
          <button className="close" onClick={() => onTerminal(false)}>Back to conversation</button>
        </div>
      )}
      <div ref={el} className="pane" hidden={terminal}>
        <LogView
          sessionId={transcript}
          transcript={transcript}
          agent={agent}
          assistant={{ intro: ASSISTANT_INTRO, notice, bar: runsInTerminal(session, state) && showTerminal }}
        />
      </div>
    </>
  );
}

export { AssistantView, LogView };
