import type { ReactNode } from "react";
import { type DriveKind } from "./types";

const DOC = <path d="M6 3h8l5 5v13H6zM9 12h7M9 16h7" />;

const SHAPES: Record<DriveKind, ReactNode> = {
  doc: DOC,
  file: DOC,
  sheet: (
    <>
      <rect x="4" y="4" width="16" height="16" rx="2" />
      <path d="M4 10h16M4 15h16M11 4v16" />
    </>
  ),
  slides: (
    <>
      <rect x="3" y="5" width="18" height="13" rx="2" />
      <path d="M8 21h8" />
    </>
  ),
  folder: <path d="M3 6h6l2 2h10v11H3z" />,
};

// What kind of Drive item a row is, in the color Google gives that kind.
export const DriveKindIcon = ({ kind }: { kind: DriveKind }) => (
  <svg className="drive-kind" data-kind={kind} viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
    {SHAPES[kind]}
  </svg>
);
