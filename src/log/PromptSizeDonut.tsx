import { useEffect, useState } from "react";
import { invoke } from "../transport";
import { FULL_CHARACTERS, promptSizeLevel, ringLines, totals, type PromptSize } from "./promptSize";

// The size of what item `itemId`'s agent started with: a ring that fills to 40,000 characters, green, amber or red,
// the total lines inside it and the total characters beside it. Hover or focus lists each source, largest first.
// Nothing shows until the answer comes.
export function PromptSizeDonut({ itemId }: { itemId: number }) {
  const [size, setSize] = useState<PromptSize | null>(null);
  useEffect(() => {
    setSize(null);
    invoke<PromptSize>("prompt_size", { itemId }).then(setSize, () => setSize(null));
  }, [itemId]);
  if (!size || !Array.isArray(size.sources)) return null;
  const { characters, lines } = totals(size.sources);
  const filled = Math.min(characters / FULL_CHARACTERS, 1) * 100;
  const counted = size.saved ? "" : ", counted from the files as they are now";
  const label = `Starting prompt: ${characters.toLocaleString()} characters, ${lines.toLocaleString()} lines${counted}`;
  return (
    <div className={`prompt-size ${promptSizeLevel(characters)}`}>
      <button type="button" className="prompt-size-ring" aria-label={label} aria-describedby="prompt-size-list">
        {/* r gives a circumference of 100, so the dash length is the percentage filled. */}
        <svg viewBox="0 0 36 36" aria-hidden="true">
          <circle cx="18" cy="18" r="15.915" className="prompt-size-track" />
          {filled > 0 && <circle cx="18" cy="18" r="15.915" className="prompt-size-fill" strokeDasharray={`${filled} ${100 - filled}`} strokeDashoffset="25" />}
          <text x="18" y="18" className="prompt-size-lines">
            {ringLines(lines)}
          </text>
        </svg>
        <span className="prompt-size-total">{characters.toLocaleString()}</span>
      </button>
      <div id="prompt-size-list" role="tooltip" className="tip prompt-size-list" tabIndex={0}>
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
      </div>
    </div>
  );
}
