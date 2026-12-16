import { memo } from "react";
import { highlight, lowlight } from "../markdown";
import { type DiffFile } from "./types";

// Drawn only while its file is open; memo on the file, which DiffView keeps the same object until the head commit changes,
// so a refresh never highlights again.
// shortcut: lines are highlighted one at a time, so a multi-line comment or string is coloured only on lines
// where its delimiters appear; highlight whole hunks if that matters.
export const DiffBody = memo(function DiffBody({ f }: { f: Pick<DiffFile, "path" | "lines"> }) {
  const ext = /\.([^./]+)$/.exec(f.path)?.[1]?.toLowerCase();
  const lang = ext && lowlight.registered(ext) ? ext : null;
  return (
    <div className="diff-body">
      <table>
        <tbody>
          {f.lines.map((l, i) => (
            <tr key={i} className={l.kind}>
              <td className="num">{l.old}</td>
              <td className="num">{l.new}</td>
              <td className="code">
                {lang && l.kind !== "hunk" && l.text.length <= 2000 ? (
                  <>
                    {l.text[0]}
                    {highlight(lang, l.text.slice(1))}
                  </>
                ) : (
                  l.text
                )}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
});
