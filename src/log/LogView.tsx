import { useEffect, useLayoutEffect, useMemo, useRef, useState, type KeyboardEvent } from "react";
import { invoke, poll, UNREACHABLE } from "../transport";
import { COMPACTING, confirmCold, onDesktop, useDraft, useSavedScroll } from "../util";
import { AddImageButton, ImageField, useImages, withImages } from "../images";
import { CopyBox } from "../markdown";
import { AskCard } from "../ask";
import { AgentIcon, ConversationIcon } from "../icons";
import { isReadOnly, useMe } from "../sharing";
import { ReadOnlyNote } from "../readonly";
import { MicButton, useDictation } from "../dictation";
import { logKey, useShowPane } from "../chat";
import { appendPage, type LoadedLog, type LogPage, oneLineArgument, openLog, prependPage, shownEntries } from "../logPage";
import { type Entry, type LogAgent } from "./types";
import { GitHubJobTimeLeft } from "./GitHubJobTimeLeft";
import { TOOL_FAMILY, toolMark, toolName } from "./toolFamily";
import { GithubRunsMenu } from "../githubRuns/GithubRunsMenu";
import { BackgroundCommandsMenu } from "../backgroundCommands/BackgroundCommandsMenu";
import { LogEntry } from "./LogEntry";
import { Question } from "./Question";
import { Time } from "./Time";
import { touch } from "./touch";
import { useTrail } from "./useTrail";
import { useUserScroll } from "./useUserScroll";
import { onTopLine } from "./caretLine";
import { imagesBlockedReason, useAgentAccountKind } from "./agentAccountKind";
import { ModelMenu } from "./ModelMenu";
import { SlackReplyContext } from "../slack/SendToSlack";
import { useSlackReply } from "../slack/useSlackReply";
import { useFollowedState, useFollowedValue } from "../follow/screenStates";
import { RawPrompt } from "./RawPrompt";
import { RawPromptTab } from "./RawPromptTab";
import { usePromptSize } from "./PromptSizeDonut";
import type { TrimmedSize } from "./PromptSizeList";
import { shortCharacters, totals } from "./promptSize";

const TIMESTAMPS_KEY = "logTimestamps";

const LOCKED_MESSAGE = "Answer or dismiss the question above before you continue.";

// An agent's transcript as a log, newest at the bottom, refreshed every second.
export function LogView({
  sessionId,
  transcript,
  agent,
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
  // Where the unsent text is saved; none for a run outside a project.
  project?: string | null;
}) {
  const el = useRef<HTMLDivElement>(null);
  const box = useRef<HTMLTextAreaElement>(null);
  const me = useMe();
  const readOnly = isReadOnly(me);
  // A conversation's prompt stays private from people invited to a chat (guest.rs).
  const hasRawPrompt = itemId !== undefined && !(conversation && me.access === "guest");
  const promptSize = usePromptSize(hasRawPrompt ? itemId : undefined);
  // The first request's size before and after trimming, once the Raw prompt tab has loaded it for this item.
  const [trimmed, setTrimmed] = useState<{ itemId: number; size: TrimmedSize } | null>(null);
  const slackReply = useSlackReply(itemId, !readOnly);
  useShowPane({ kind: "log", key: logKey(sessionId, transcript), name: agent.name, pane: agent.pane ?? null });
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
  const accountKind = useAgentAccountKind(agent.pane);
  const pictures = useImages(box, project, `log:${sessionId}`, imagesBlockedReason(accountKind));
  const dictation = useDictation(box, text, setText, setSendError, sessionId);
  const [loaded, setLoaded] = useState<LoadedLog | null>(null);
  const log = useMemo(() => loaded && shownEntries(loaded), [loaded]);
  const [error, setError] = useState<string | null>(null);
  // The key of the log's last entry when Escape stopped the agent ("" for none): hides the spinner until a message is
  // sent after it.
  const [stopped, setStopped] = useState<string | null>(null);
  // shortcut: same localStorage store as the selection.
  const [savedTimes, setTimes] = useState<boolean>(() => JSON.parse(localStorage.getItem(TIMESTAMPS_KEY) ?? "false"));
  const times = useFollowedValue("timestamps", savedTimes);
  const [savedTrail, setTrail] = useTrail(project, `log:${sessionId}`);
  const trail = useFollowedValue(`trail:${sessionId}`, savedTrail);
  const [tab, setTab] = useFollowedState<"transcript" | "raw">(`log-tab:${sessionId}`, "transcript");
  const shown = terminal ? "terminal" : tab;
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
    ...(!hasRawPrompt
      ? []
      : [{ id: "raw", label: promptSize ? `Raw prompt · ${shortCharacters(totals(promptSize.sources).characters)}` : "Raw prompt", run: () => pick("raw"), disabled: switching, title: leave }]),
  ];
  // The share of its context window the agent's context holds, as Claude Code's status line shows it.
  const used = agent.tokens != null && agent.contextWindow ? Math.min(1, agent.tokens / agent.contextWindow) : null;

  useEffect(() => {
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
  const research = agent.name.startsWith("research-") && !conversation;
  // A conversation is always passed working: derive it from the log: working until the agent's text arrives, or while
  // Claude Code compacts it.
  const last = log?.[log.length - 1]?.kind;
  const working =
    (conversation ? (last !== undefined && last !== "text" && last !== "interrupted") || !!agent.compacting : agent.working) &&
    (stopped === null || !!log?.slice(log.findIndex((e) => e.key === stopped) + 1).some((e) => e.kind === "message"));
  // What was sent to the agent, oldest first, for Up/Down and for Escape to put back.
  const sentMessages = () => (log ?? []).flatMap((x) => (x.kind === "task" || x.kind === "message" ? [x.text] : []));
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
      // Just `exit` ends the agent, so a prompt or a cold start does not hold it back.
      const exiting = text.trim() === "exit" && !pictures.images.length;
      // Typed text and Enter would answer the prompt instead.
      if (!exiting && agent.asked) setSendError(`Not sent: the agent is waiting for an answer to the question above. Answer it, then send again. Your text is kept.`);
      else if (!exiting && (await invoke<boolean>("pane_prompting", { pane })))
        setSendError(`Not sent: the agent is asking a question or for permission in its terminal. Answer it there, then send again. Your text is kept.`);
      else if (exiting || (await confirmCold(pane))) {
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
        {onTerminal && (conversation ? <ConversationIcon name={agent.agentName} /> : <AgentIcon label="Queue worker" onGitHub={agent.onGitHub} />)}
        {agent.githubEndsAt != null && <GitHubJobTimeLeft endsAt={agent.githubEndsAt} />}
        {agent.persona && <span className="persona">Persona: {agent.persona}</span>}
        {readOnly
          ? agent.model && <span className="persona">{agent.model.replace(/^claude-/, "")}</span>
          : <ModelMenu model={agent.model} agent={{ pane: agent.pane, onGitHub: agent.onGitHub, accountKind }} onError={setSendError} />}
        {agent.tokens != null && (
          <span className="persona" title={used === null ? undefined : `${Math.round(used * 100)}% of its ${Math.round(agent.contextWindow! / 1000)}k context window used`}>
            {Math.round(agent.tokens / 1000)}k
          </span>
        )}
        {onTerminal && (
          <>
            <span className="log-tabs" role="tablist" aria-label="Agent view">
              {tabs.map((t) =>
                t.id === "raw" ? (
                  <RawPromptTab key={t.id} selected={shown === t.id} disabled={t.disabled} title={t.title} onClick={t.run} size={promptSize} trimmed={trimmed && trimmed.itemId === itemId ? trimmed.size : null} />
                ) : (
                  <button key={t.id} role="tab" aria-selected={shown === t.id} disabled={t.disabled} title={t.title} onClick={t.run}>
                    {t.label}
                  </button>
                ),
              )}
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
          {itemId !== undefined && <GithubRunsMenu itemId={itemId} />}
          <BackgroundCommandsMenu sessionId={sessionId} transcript={transcript} />
          <div className="log-switches">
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
        </div>
      )}
      {shown === "raw" && hasRawPrompt && itemId !== undefined && <RawPrompt itemId={itemId} onTrimmed={(size) => setTrimmed({ itemId, size })} />}
      {/* Hidden, not unmounted, behind the other tabs, so the log keeps its place and the box its text. */}
      <div className="pane" hidden={shown !== "transcript"}>
        {error && <p className="error">{error}</p>}
        <div
          ref={el}
          className={times ? "log timed" : "log"}
          data-loads-older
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
            <SlackReplyContext.Provider value={slackReply}>
            {items.length
              ? items.map((e, i) => {
                if (Array.isArray(e))
                  return e.length ? (
                    <div key={e[0].key} data-anchor={e[0].key} className="log-row">
                      <span className="log-steps">
                        <span className="log-steps-label">Tool calls:</span>
                        {e.map((t) => (
                          <span key={t.key} className={`step ${TOOL_FAMILY[t.name] ?? ""}`} title={`${toolName(t.name)} ${oneLineArgument(t.name, t.arg)}`}>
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
                // A reply of Claude's gets Send to Slack in a Slack thread's log; one with code blocks gets it on each block instead.
                return (
                  <div key={e.key} data-anchor={e.key} className="log-row">
                    {times && e.time && <Time iso={e.time} />}
                    <CopyBox text={copy} sendable={e.kind === "text" && !e.text.includes("```")}>
                      {research && i === 0 && atStart && e.kind === "task" ? <Question text={e.text} /> : <LogEntry e={e} newest={e.key === newestTool} agentName={agent.agentName} oneLine={trail} />}
                    </CopyBox>
                  </div>
                );
              })
              : "No messages yet."}
            </SlackReplyContext.Provider>
            {agent.asked && (
              <div className="log-row">
                <AskCard key={agent.asked.time || agent.asked.questions[0]?.question} asked={agent.asked} pane={agent.pane} project={project} />
              </div>
            )}
            {working && !agent.asked && (
              <div className="log-row" aria-live="off">
                {agent.compacting ? (
                  <span className="log-compacting">
                    <span className="spinner" role="img" aria-label="Working" />
                    {COMPACTING}
                  </span>
                ) : (
                  <span className="spinner" role="img" aria-label="Working" />
                )}
              </div>
            )}
          </div>
        </div>
        {readOnly ? (
          <ReadOnlyNote />
        ) : agent.pane ? (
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
                    const placed = next !== null && next >= 0 && (up ? onTopLine(t) : !text.slice(t.selectionEnd).includes("\n"));
                    if (next !== null && placed) {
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
