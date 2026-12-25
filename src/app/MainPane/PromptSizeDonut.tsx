import { usePoll } from "../../util";
import { FULL_BYTES, formatSize, promptSizeLevel, ringLines, totals, type PromptSource } from "./promptSize";

// How often the size is read again, for edits to CLAUDE.md and rules files on disk.
const POLL_MS = 3000;

// The size of what a new queue worker of project `projectId` starts with: a ring that fills to 40 KB, green, amber or
// red, the total lines inside it and the total size beside it. Hover or focus lists each source, largest first.
// Nothing shows until the first answer; give it the project as its key, so a switch starts empty.
export function PromptSizeDonut({ projectId, production }: { projectId: string; production: boolean }) {
  // The Production switch adds or removes the production rules, so a change reads the size again at once.
  const [result] = usePoll<PromptSource[]>("prompt_size", "", true, POLL_MS, undefined, undefined, production ? 1 : 0, projectId);
  if (!Array.isArray(result)) return null;
  const { bytes, lines } = totals(result);
  const size = formatSize(bytes);
  const filled = Math.min(bytes / FULL_BYTES, 1) * 100;
  const label = `Starting prompt of a new worker: ${size}, ${lines.toLocaleString()} lines`;
  return (
    <div className={`prompt-size ${promptSizeLevel(bytes)}`}>
      <button type="button" className="prompt-size-ring" aria-label={label} aria-describedby="prompt-size-list">
        {/* r gives a circumference of 100, so the dash length is the percentage filled. */}
        <svg viewBox="0 0 36 36" aria-hidden="true">
          <circle cx="18" cy="18" r="15.915" className="prompt-size-track" />
          {filled > 0 && <circle cx="18" cy="18" r="15.915" className="prompt-size-fill" strokeDasharray={`${filled} ${100 - filled}`} strokeDashoffset="25" />}
          <text x="18" y="18" className="prompt-size-lines">
            {ringLines(lines)}
          </text>
        </svg>
        <span className="prompt-size-total">{size}</span>
      </button>
      <div id="prompt-size-list" role="tooltip" className="tip prompt-size-list" tabIndex={0}>
        <strong>What a new worker starts with</strong>
        <table>
          <thead>
            <tr>
              <th scope="col">Source</th>
              <th scope="col">Size</th>
              <th scope="col">Lines</th>
            </tr>
          </thead>
          <tbody>
            {result.map((s) => (
              <tr key={s.name}>
                <td>{s.name}</td>
                <td>{formatSize(s.bytes)}</td>
                <td>{s.lines.toLocaleString()}</td>
              </tr>
            ))}
          </tbody>
          <tfoot>
            <tr>
              <th scope="row">Total</th>
              <td>{size}</td>
              <td>{lines.toLocaleString()}</td>
            </tr>
          </tfoot>
        </table>
      </div>
    </div>
  );
}
