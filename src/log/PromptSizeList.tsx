import type { ReactNode } from "react";
import { totals, type PromptSize } from "./promptSize";

// The first request's size before and after the proxy trimmed it, from `raw_prompt`.
export type TrimmedSize = { beforeCharacters: number; afterCharacters: number };

// The Raw prompt tab's tooltip: each source the agent started with, largest first, with their total; the first
// request's size before and after trimming once the tab has loaded it; and `children` below.
export function PromptSizeList({ id, size, trimmed, children }: { id: string; size: PromptSize; trimmed: TrimmedSize | null; children?: ReactNode }) {
  const { characters, lines } = totals(size.sources);
  return (
    <div id={id} role="tooltip" className="tip prompt-size-list" tabIndex={0}>
      <strong>What this agent started with</strong>
      {!size.saved && <p>This agent started before Harness saved what it starts with, so these are the files as they are now.</p>}
      <table>
        <thead>
          <tr>
            <th scope="col">Source</th>
            <th scope="col">Characters</th>
            <th scope="col">Lines</th>
          </tr>
        </thead>
        <tbody>
          {size.sources.map((s) => (
            <tr key={s.name}>
              <td>{s.name}</td>
              <td>{s.characters.toLocaleString()}</td>
              <td>{s.lines.toLocaleString()}</td>
            </tr>
          ))}
        </tbody>
        <tfoot>
          <tr>
            <th scope="row">Total</th>
            <td>{characters.toLocaleString()}</td>
            <td>{lines.toLocaleString()}</td>
          </tr>
        </tfoot>
      </table>
      {trimmed && (
        <p className="prompt-size-trimmed">
          First request before trimming: {trimmed.beforeCharacters.toLocaleString()} characters · After: {trimmed.afterCharacters.toLocaleString()}
        </p>
      )}
      {children}
    </div>
  );
}
