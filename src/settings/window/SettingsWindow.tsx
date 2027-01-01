import { type RefObject, useId, useRef } from "react";
import { usePhone } from "../../util";
import { useModal } from "../../about/useModal";
import { CloseButton } from "./CloseButton";
import { SettingsIcon } from "./SettingsIcon";
import { panelId, type SettingsPage, SettingsPageList, tabId } from "./SettingsPageList";
import { useFollowedState } from "../../follow/screenStates";

// The window of the app's settings and of a project's: its pages listed on the left and the open one on the right. A
// phone shows the list first, then a page with a button back to it. Every page stays mounted, so an open edit keeps
// its text. `project` names the project the settings are for. `startPage` opens that page, on a phone too, instead of
// the first. `close` stores what is still unsaved before it closes.
export function SettingsWindow(props: {
  dialog: RefObject<HTMLDialogElement | null>;
  project?: string;
  pages: SettingsPage[];
  startPage?: string;
  error?: string | null;
  close: () => void;
  onClose: () => void;
}) {
  const { dialog, project, pages, startPage, error, close, onClose } = props;
  useModal(dialog);
  const phone = usePhone();
  const id = useId();
  const titleId = useId();
  const back = useRef<HTMLButtonElement>(null);
  const list = useRef<HTMLElement>(null);
  const main = useRef<HTMLDivElement>(null);
  const [picked, setOpen] = useFollowedState(`settings-page:${project ?? ""}`, startPage ?? pages[0].name);
  // A presenter's window may have a page this one does not.
  const open = pages.some((p) => p.name === picked) ? picked : pages[0].name;
  // On the phone: whether a page covers the list.
  const [pageShown, setPageShown] = useFollowedState("settings-page-shown", startPage !== undefined);

  function openPage(name: string) {
    setOpen(name);
    setPageShown(true);
    if (main.current) main.current.scrollTop = 0;
    if (phone) requestAnimationFrame(() => back.current?.focus());
  }
  function backToList() {
    setPageShown(false);
    requestAnimationFrame(() => list.current?.querySelector<HTMLElement>('[aria-selected="true"]')?.focus());
  }

  return (
    <dialog
      ref={dialog}
      className="settings-window"
      aria-labelledby={titleId}
      onClose={onClose}
      onCancel={(e) => {
        e.preventDefault();
        close();
      }}
    >
      <nav ref={list} hidden={phone && pageShown}>
        <h2 data-drags-dialog>
          <span id={titleId}>
            {project && !phone && <small>Project</small>}
            {project ? (phone ? `${project} settings` : project) : "Settings"}
          </span>
          {phone && <CloseButton close={close} />}
        </h2>
        <SettingsPageList pages={pages} open={open} openPage={openPage} id={id} phone={phone} />
      </nav>
      <div className="settings-window-main" ref={main} hidden={phone && !pageShown}>
        <div className="settings-window-head" data-drags-dialog>
          {phone && (
            <button ref={back} type="button" className="settings-back" onClick={backToList}>
              <SettingsIcon name="back" size={20} />
              Settings
            </button>
          )}
          <h3>{open}</h3>
          {!phone && <CloseButton close={close} />}
        </div>
        {pages.map((p) => (
          <div key={p.name} role="tabpanel" id={panelId(id, p.name)} aria-labelledby={tabId(id, p.name)} hidden={p.name !== open}>
            {p.content}
          </div>
        ))}
        {error && (
          <p className="error settings-window-error" role="alert">
            {error}
          </p>
        )}
      </div>
    </dialog>
  );
}
