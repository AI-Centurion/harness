import { memo } from "react";
import { Markdown } from "../markdown";

// A research agent's task: the user's question first, then the rest of its brief.
export const Question = memo(function Question({ text }: { text: string }) {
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
