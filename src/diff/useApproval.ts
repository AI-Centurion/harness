import { useState } from "react";
import { invoke } from "../transport";

export function useApproval(cwd: string, number: number) {
  const [approve, setApprove] = useState<"idle" | "approving" | "approved">("idle");
  const [approveError, setApproveError] = useState<string | null>(null);
  const start = (requested: boolean) => {
    setApprove("approving");
    setApproveError(null);
    invoke(requested ? "approve_pull_request" : "add_reviewer_and_approve", { cwd, number }).then(
      () => setApprove("approved"),
      (e) => {
        setApproveError(String(e));
        setApprove("idle");
      },
    );
  };
  return { approve, approveError, start };
}
