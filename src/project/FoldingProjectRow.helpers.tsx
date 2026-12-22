import { type ComponentProps, useState } from "react";
import { ProjectRow } from "../project";

// The row with its fold held as the app holds it (useChatSwitch): selecting another project unfolds it.
export function FoldingProjectRow(props: Omit<ComponentProps<typeof ProjectRow>, "folded" | "onToggleFolded">) {
  const [folded, setFolded] = useState(false);
  if (folded && !props.selected) setFolded(false);
  return <ProjectRow {...props} folded={folded} onToggleFolded={() => setFolded(!folded)} />;
}
