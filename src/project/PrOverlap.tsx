import { type ReactNode } from "react";

// The rows of pull requests that change the same files, joined by a bar, .
export function PrOverlap({ children }: { children: ReactNode }) {
  return (
    <li className="pr-overlap">
      <ul>{children}</ul>
    </li>
  );
}
