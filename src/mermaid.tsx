import { useEffect, useState } from "react";
import type { Mermaid } from "mermaid";

// Mermaid is large, so it loads with the first diagram shown, not with the app. "strict" escapes HTML in labels,
// removes scripts from the SVG and turns off click handlers, so a diagram cannot run code in the app window.
let loaded: Promise<Mermaid> | null = null;
const loadMermaid = () =>
  (loaded ??= import("mermaid").then(({ default: mermaid }) => {
    mermaid.initialize({ startOnLoad: false, securityLevel: "strict", theme: "dark", suppressErrorRendering: true });
    return mermaid;
  }));

// Each drawing needs an id no other element on the page has.
let drawings = 0;

// A ```mermaid code block drawn as its diagram. Until it is drawn, and if it cannot be, the source shows as code.
function MermaidDiagram({ source }: { source: string }) {
  const [drawn, setDrawn] = useState<{ svg?: string; error?: string }>({});
  useEffect(() => {
    let live = true;
    setDrawn({});
    loadMermaid()
      .then((mermaid) => mermaid.render(`mermaid-${++drawings}`, source))
      .then(
        ({ svg }) => live && setDrawn({ svg }),
        (e) => live && setDrawn({ error: e instanceof Error ? e.message : String(e) }),
      );
    return () => void (live = false);
  }, [source]);
  // The SVG comes from Mermaid's strict mode, which sanitizes it with DOMPurify.
  if (drawn.svg) return <div className="mermaid" role="img" aria-label="Diagram" dangerouslySetInnerHTML={{ __html: drawn.svg }} />;
  return (
    <>
      <pre>
        <code>{source}</code>
      </pre>
      {drawn.error && <p className="error">Diagram not drawn: {drawn.error}</p>}
    </>
  );
}

export { MermaidDiagram };
