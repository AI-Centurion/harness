import { NewItemDialog } from "../queue";
import { type PullRequestDiff } from "./types";
import { type ChatStarter } from "./DiffView";
import { type PrDialogProps } from "./RequestChangesDialog";

export function PrChatDialog({ project, name, cwd, number, reference, pr, chat, onClose }: PrDialogProps & { name: string; pr: PullRequestDiff; chat: ChatStarter }) {
  return (
    <NewItemDialog
      project={project}
      name={name}
      talk
      subject={`${reference} ${pr.title}`}
      draft={`talk:${cwd}#${number}`}
      error={chat.error}
      onAdd={(text, images, model) => chat.onStart(`About pull request ${reference} (${pr.title}, branch ${pr.headRefName}, ${pr.url}):\n\n${text}`, images, model)}
      onClose={onClose}
    />
  );
}
