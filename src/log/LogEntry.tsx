import { memo } from "react";
import { AttachmentImage, Markdown, splitImages } from "../markdown";
import { type Entry } from "./types";
import { LogDiff } from "./LogDiff";
import { TOOL_FAMILY, toolName } from "./toolFamily";
import { oneLineArgument } from "../logPage";

const SUMMARY_LENGTH = 80;

// The first line of `text` with words in it, cut to SUMMARY_LENGTH characters: the one line a folded Harness message
// shows, so an agent that starts its message with "Woken by waker.sh" is folded to exactly that.
function firstLine(text: string): string {
  const line = text.split("\n").map((l) => l.trim()).find((l) => l) ?? "Image";
  return line.length > SUMMARY_LENGTH ? `${line.slice(0, SUMMARY_LENGTH - 1).trimEnd()}…` : line;
}

// A task or message posted to the agent: the user's in blue, Harness's in purple and folded to its first line when there
// is more to show, so a long one Harness posts takes one row until opened.
function MessageEntry({ e }: { e: Extract<Entry, { kind: "task" | "message" }> }) {
  const { text, images } = splitImages(e.text);
  const body = (
    <>
      {text && <Markdown text={text} />}
      {images.length > 0 && <div className="log-images">{images.map((i) => <AttachmentImage key={i} source={i} />)}</div>}
    </>
  );
  const summary = firstLine(text);
  const folded = e.auto && (summary !== text.trim() || images.length > 0);
  return (
    <div className={e.auto ? "log-message auto" : "log-message"}>
      <div className="log-from">{e.kind === "task" ? "Task" : "Message"}{e.auto && " from Harness"}</div>
      {folded ? (
        <details className="log-folded">
          <summary>{summary}</summary>
          {body}
        </details>
      ) : body}
    </div>
  );
}

// An entry is a new object only when its row changes (logPage.ts), so a refresh re-parses only those. `newest`: the log's last
// tool call, the only one whose edit shows its diff; earlier edits stay one line. `agentName`: the agent's own name,
// shown above each of its replies when it has one. `oneLine`: Trail is on, so a Bash call shows one line of its command
// (`oneLineArgument`), not the whole of it.
export const LogEntry = memo(function LogEntry({ e, newest, agentName, oneLine }: { e: Entry; newest?: boolean; agentName?: string | null; oneLine?: boolean }) {
  switch (e.kind) {
    case "task":
    case "message":
      return <MessageEntry e={e} />;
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
          <span className={`tool-name ${TOOL_FAMILY[e.name] ?? ""}`}>{toolName(e.name)}</span>{" "}
          <span className="log-tool-argument">{oneLine ? oneLineArgument(e.name, e.arg) : e.arg}</span>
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
}, (a, b) => a.e === b.e && a.newest === b.newest && a.agentName === b.agentName && a.oneLine === b.oneLine);
