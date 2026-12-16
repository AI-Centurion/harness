import { useMemo } from "react";
import { Markdown } from "../markdown";

// HTML comments come from description templates; the renderer would show them as text.
export function useDescription(body: string, cwd: string) {
  const text = body.replace(/<!--[\s\S]*?-->/g, "").trim();
  return useMemo(() => text && <Markdown text={text} html cwd={cwd} />, [text, cwd]);
}
