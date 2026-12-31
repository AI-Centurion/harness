import { CodeIcon, DocumentIcon } from "../icons";

// Switches a Markdown file between its changed lines (the code icon) and its changes rendered as a document (the page icon).
export function ViewSwitch({ document, onChange }: { document: boolean; onChange: () => void }) {
  return (
    <button className="view-switch" role="switch" aria-checked={document} aria-label="Show the changes as a document" title={document ? "Show the changed lines" : "Show the changes as a document"} onClick={onChange}>
      <span className="view-code">
        <CodeIcon />
      </span>
      <span className="view-document">
        <DocumentIcon />
      </span>
    </button>
  );
}
