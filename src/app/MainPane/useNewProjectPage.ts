import { useState } from "react";
import type { Project, View } from "../../util";

// Whether the main pane shows the new project page of `selected`: while the project is `empty`, and, once something
// was added from the page, until the pane shows something else, so the page's banner can offer the next step.
// `keep` is called as the page adds.
export function useNewProjectPage(selected: Project | null | undefined, empty: boolean, view: View | null) {
  const [kept, setKept] = useState<{ project: string; session: string | undefined } | null>(null);
  const plain = !view || Object.keys(view).every((k) => k === "session");
  const shown = !!selected && (empty || (kept?.project === selected.id && kept.session === view?.session && plain));
  const keep = () => selected && setKept({ project: selected.id, session: view?.session });
  return { shown, keep };
}
