import { CodeIcon, DocumentIcon } from "../icons";

// Switches a Markdown file between its changed lines (the code icon) and the document it renders to (the page icon).
export function ViewSwitch({ document, onChange }: { document: boolean; onChange: () => void }) {
  return (
    <button className="view-switch" role="switch" aria-checked={document} aria-label="Show as document" title={document ? "Show the changed lines" : "Show the document"} onClick={onChange}>
      <span className="view-code">
        <CodeIcon />
      </span>
      <span className="view-document">
        <DocumentIcon />
      </span>
    </button>
  );
}
