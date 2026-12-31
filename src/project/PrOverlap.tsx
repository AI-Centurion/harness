import { type ReactNode } from "react";
import { type Overlap } from "./overlaps";

// The rows of pull requests that change the same files, joined by a bar, under a line that names the file.
export function PrOverlap({ overlap, children }: { overlap: Overlap; children: ReactNode }) {
  return (
    <li className="pr-overlap">
      <p title={overlap.files.join("\n")}>{overlap.text}</p>
      <ul>{children}</ul>
    </li>
  );
}
