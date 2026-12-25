import { isFollowing } from "./session";

// Opens a dialog of the page: as a modal, or, when the presenter opened it, over the page but with this person's chat
// and Stop following still usable. A browser too old for popovers shows it in the page.
export function showDialog(dialog: HTMLDialogElement | null) {
  if (!dialog) return;
  if (!isFollowing()) return dialog.showModal();
  dialog.dataset.followed = "";
  if (!dialog.showPopover) return dialog.show();
  dialog.popover = "manual";
  dialog.showPopover();
}
