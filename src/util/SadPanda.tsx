import { type ReactNode } from "react";

// What a sad panda stands for: a full limit (queue.rs `FullLimits`), that is every worker busy, this project's Work in
// Progress Limit reached, or every queue working tree in use; or macOS memory pressure holding back every start.
export type PandaMark = "robot" | "wip" | "folder" | "memory";

// The badge in a sad panda's lower right corner that says what keeps items from starting.
const PANDA_MARKS: Record<PandaMark, ReactNode> = {
  robot: (
    <g className="panda-mark">
      <path d="M17 10.6v1.2" stroke="currentColor" strokeWidth="0.8" strokeLinecap="round" />
      <circle cx="17" cy="10.4" r="0.7" fill="currentColor" />
      <rect x="13.4" y="11.8" width="7.2" height="6" rx="1.4" fill="currentColor" />
      <circle cx="15.6" cy="14.6" r="0.9" fill="#fff" />
      <circle cx="18.4" cy="14.6" r="0.9" fill="#fff" />
    </g>
  ),
  wip: (
    <g className="panda-mark">
      <rect x="10.6" y="12" width="9.4" height="6" rx="1.4" fill="currentColor" />
      <text x="15.3" y="16.6" textAnchor="middle" fontSize="4.4" fontWeight="700" fill="#fff" fontFamily="system-ui, sans-serif">
        WIP
      </text>
    </g>
  ),
  folder: (
    <g className="panda-mark">
      <path d="M12.6 12.2h2.8l1 1.1h3.4v4.5h-7.2z" fill="currentColor" />
      <path d="M12.6 14.2h7.2" stroke="#fff" strokeWidth="0.6" />
    </g>
  ),
  memory: (
    <g className="panda-mark">
      <path d="M14.2 10.9v1M16 10.9v1M17.8 10.9v1M14.2 16.9v1M16 16.9v1M17.8 16.9v1" stroke="currentColor" strokeWidth="0.7" />
      <rect x="12.8" y="11.9" width="6.4" height="5" rx="0.8" fill="currentColor" />
      <rect x="14.6" y="13.4" width="2.8" height="2" rx="0.3" fill="#fff" />
    </g>
  ),
};

// A sad panda on a queue heading for what keeps its items from starting; `mark` says what, and `title` is the hover
// text that says it in words.
export function SadPanda({ mark, title }: { mark: PandaMark; title: string }) {
  return (
    <svg className="sad-panda" data-mark={mark} viewBox="0 0 20 18" width="20" height="18" role="img" aria-label={title}>
      <title>{title}</title>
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
      {PANDA_MARKS[mark]}
    </svg>
  );
}
