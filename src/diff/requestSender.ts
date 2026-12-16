import { invoke } from "../transport";
import { type QueueItem } from "../util";
import { type PullRequestDiff, type SendRequest } from "./types";

export function makeRequestSender(cwd: string, number: number, pr: PullRequestDiff, ref: string, holder: QueueItem | undefined): SendRequest {
  return (instruction, kind = "change") =>
    holder
      ? invoke("send_to_pane", { pane: holder.worker_pane, text: `In pull request ${ref} (${pr.title}, branch ${pr.headRefName}): ${instruction}` }).then(
          () => "Sent to the agent working on it.",
        )
      : invoke<string>("add_finishing_item", {
          cwd,
          kind,
          number,
          title: pr.title,
          branch: pr.headRefName,
          note: kind === "change" ? instruction : "",
        }).then(describeQueueResult);
}

const describeQueueResult = (r: string) =>
  r === "started" ? "Started the existing conflict item." : r === "skipped" ? "An agent is already resolving its conflicts." : "Added to the front of the queue.";
