import { useEffect, useRef, type KeyboardEvent } from "react";
import { type ContextTab } from "./staged";

export function ContextTabs({ tabs, tab, onTab }: { tabs: [ContextTab, string][]; tab: ContextTab; onTab: (tab: ContextTab) => void }) {
  // Left and Right move between the tabs, as in any tab list. The focus moves to the new tab once its panel has mounted,
  // so the Folder tab's filter does not take it.
  const byKey = useRef(false);
  useEffect(() => {
    if (byKey.current) document.getElementById(`contexts-tab-${tab}`)?.focus();
    byKey.current = false;
  }, [tab]);
  function onKeyDown(e: KeyboardEvent<HTMLDivElement>) {
    if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
    e.preventDefault();
    byKey.current = true;
    const step = e.key === "ArrowRight" ? 1 : tabs.length - 1;
    onTab(tabs[(tabs.findIndex(([kind]) => kind === tab) + step) % tabs.length][0]);
  }

  return (
    <div role="tablist" aria-label="Kind of context" className="tabs" onKeyDown={onKeyDown}>
      {tabs.map(([kind, label]) => (
        <button
          key={kind}
          type="button"
          role="tab"
          id={`contexts-tab-${kind}`}
          aria-selected={tab === kind}
          aria-controls="contexts-panel"
          tabIndex={tab === kind ? 0 : -1}
          onClick={() => onTab(kind)}
        >
          {label}
        </button>
      ))}
    </div>
  );
}
