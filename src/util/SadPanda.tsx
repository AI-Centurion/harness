import { type ReactNode } from "react";

// What a sad panda stands for: a full limit (queue.rs `FullLimits`), that is every worker busy, this project's Work in
// Progress Limit reached, or every queue working tree in use; or macOS memory pressure holding back every start.
export type PandaMark = "robot" | "wip" | "folder" | "memory";

// The badge beside a sad panda's head, drawn at x 18 to 40 of a 40-wide canvas, that says what keeps items from starting.
const PANDA_MARKS: Record<PandaMark, ReactNode> = {
  robot: (
    <g className="panda-mark">
      <path d="M29 0.6v3.4" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" />
      <circle cx="29" cy="1.6" r="1.6" fill="currentColor" />
      <rect x="21" y="4.4" width="16" height="13.6" rx="3" fill="currentColor" />
      <circle cx="25.6" cy="10.4" r="2.1" fill="#fff" />
      <circle cx="32.4" cy="10.4" r="2.1" fill="#fff" />
      <rect x="25.4" y="14.2" width="7.2" height="1.6" rx="0.8" fill="#fff" />
    </g>
  ),
  wip: (
    <g className="panda-mark">
      <rect x="18" y="1" width="22" height="16" rx="3" fill="currentColor" />
      <text x="29" y="13.6" textAnchor="middle" fontSize="10" fontWeight="700" fill="#fff" fontFamily="system-ui, sans-serif">
        WIP
      </text>
    </g>
  ),
  folder: (
    <g className="panda-mark">
      <path d="M21 3h6.4l2.4 2.8H37a1 1 0 0 1 1 1V16a1 1 0 0 1-1 1H21a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1z" fill="currentColor" />
      <path d="M20 9h18" stroke="#fff" strokeWidth="1.2" />
    </g>
  ),
  memory: (
    <g className="panda-mark">
      <path d="M24.5 0.6v3.4M29 0.6v3.4M33.5 0.6v3.4M24.5 14v3.4M29 14v3.4M33.5 14v3.4" stroke="currentColor" strokeWidth="1.6" />
      <rect x="21" y="3.6" width="16" height="10.8" rx="2" fill="currentColor" />
      <rect x="25.4" y="6.8" width="7.2" height="4.4" rx="0.8" fill="#fff" />
    </g>
  ),
};

// A sad panda's head, shown once on a queue heading; the badges beside it say what keeps items from starting.
export function SadPanda() {
  return (
    <svg className="sad-panda" viewBox="0 0 16 18" width="16" height="18" aria-hidden="true">
      <circle cx="3.5" cy="4" r="2.2" fill="#222" />
      <circle cx="12.5" cy="4" r="2.2" fill="#222" />
      <circle cx="8" cy="9" r="6" fill="#fff" stroke="#222" strokeWidth="0.8" />
      <ellipse cx="5.6" cy="8.4" rx="1.5" ry="1.9" fill="#222" transform="rotate(25 5.6 8.4)" />
      <ellipse cx="10.4" cy="8.4" rx="1.5" ry="1.9" fill="#222" transform="rotate(-25 10.4 8.4)" />
      <circle cx="5.8" cy="8.6" r="0.5" fill="#fff" />
      <circle cx="10.2" cy="8.6" r="0.5" fill="#fff" />
      <path d="M4.6 6.4l1.6-0.7M11.4 6.4l-1.6-0.7" stroke="#222" strokeWidth="0.6" strokeLinecap="round" />
      <ellipse cx="8" cy="10.6" rx="0.8" ry="0.5" fill="#222" />
      <path d="M6.6 13c0.8-0.8 2-0.8 2.8 0" fill="none" stroke="#222" strokeWidth="0.7" strokeLinecap="round" />
      <path d="M5.4 10.2v1.2" stroke="#4a90d9" strokeWidth="0.7" strokeLinecap="round" />
    </svg>
  );
}

// One badge of `PANDA_MARKS`, cropped to its own svg; `mark` says what is full, and `title` is the hover text that says
// it in words.
export function PandaBadge({ mark, title }: { mark: PandaMark; title: string }) {
  return (
    <svg className="panda-badge" data-mark={mark} viewBox="18 0 22 18" width="22" height="18" role="img" aria-label={title}>
      <title>{title}</title>
      {PANDA_MARKS[mark]}
    </svg>
  );
}
