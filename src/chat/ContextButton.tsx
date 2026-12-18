import { ContextIcon } from "../icons";
import { type ChatProject } from "./types";

// "All projects", or the projects' names joined with commas, or "no projects".
const contextNames = (all: boolean, named: ChatProject[]) => (all ? "All projects" : named.map((p) => p.name).join(", ") || "no projects");

// The open tab's context button: the book and "All" (`all`: every project) or the number of projects, naming them on hover.
export function ContextButton({ all = false, named, onClick }: { all?: boolean; named: ChatProject[]; onClick: () => void }) {
  const label = `Chat context: ${contextNames(all, named)}`;
  return (
    <button className="chat-tab-icon" aria-label={label} title={label} onClick={onClick}>
      <ContextIcon />
      {all ? "All" : named.length}
    </button>
  );
}
