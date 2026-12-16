import { MarkIcon, WARNING_PATH } from "./MarkIcon";

export function FailedChecksMark({ failing }: { failing: string[] }) {
  return <MarkIcon tone="failed" label="Checks failed" tooltip={`Checks failed: ${failing.join(", ")}`} path={WARNING_PATH} />;
}
