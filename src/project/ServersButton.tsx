import { useRef, useState, type RefObject } from "react";
import { openLink, plural, type Server } from "../util";
import { ServerIcon, TrashIcon } from "../icons";
import { MenuBackdrop } from "./MenuBackdrop";
import { serverLabel, serverTitle } from "./serverLabel";
import { useSidebarPopup } from "./useSidebarPopup";

// The server icon and count on a project's heading, for the servers its agents left running (`harness server`). A click
// lists them; each opens in the browser, and its delete button stops it and deletes its copy of the working tree.
export function ServersButton({ project, servers, onStop }: { project: string; servers: Server[]; onStop: (id: number) => void }) {
  const [open, setOpen] = useState(false);
  const trigger = useRef<HTMLButtonElement>(null);
  const count = plural(servers.length, "server", "servers");
  return (
    <>
      <button
        ref={trigger}
        className="servers"
        aria-label={`${count} of ${project}`}
        title={`${count} left running`}
        aria-haspopup="dialog"
        aria-expanded={open}
        onClick={() => setOpen(true)}
      >
        <ServerIcon />
        <span aria-hidden="true">{servers.length}</span>
      </button>
      {open && <ServerList project={project} servers={servers} trigger={trigger} onStop={onStop} onClose={() => setOpen(false)} />}
    </>
  );
}

// The list a click on the server icon opens. A backdrop takes every click outside it and only closes it; Escape closes
// it too, and so does moving focus out of it.
function ServerList({
  project,
  servers,
  trigger,
  onStop,
  onClose,
}: {
  project: string;
  servers: Server[];
  trigger: RefObject<HTMLButtonElement | null>;
  onStop: (id: number) => void;
  onClose: () => void;
}) {
  const list = useRef<HTMLDivElement>(null);
  useSidebarPopup(list, trigger, onClose);

  function closeAndRefocus() {
    onClose();
    trigger.current?.focus();
  }

  return (
    <>
      <MenuBackdrop onDismiss={closeAndRefocus} />
      <div
        ref={list}
        role="dialog"
        aria-label={`Servers of ${project}`}
        className="menu server-list"
        onKeyDown={(e) => {
          if (e.key !== "Escape") return;
          e.stopPropagation();
          closeAndRefocus();
        }}
        // A press would move focus to the sidebar (WebKit does not focus a pressed button) and close the list before the
        // click, so keep focus where it is.
        onMouseDown={(e) => e.preventDefault()}
        // A deleted server's button leaves without moving focus anywhere, so only focus that lands elsewhere closes it.
        onBlur={(e) => {
          if (e.relatedTarget && !list.current?.contains(e.relatedTarget as Node)) onClose();
        }}
      >
        <ul>
          {servers.map((s) => (
            <li key={s.id}>
              <button className="server" disabled={!s.running} title={serverTitle(s)} onClick={() => openLink(s.url, true)}>
                <span className="server-name">{serverLabel(s)}</span>
                <span className="server-url">{s.running ? s.url : "stopped"}</span>
              </button>
              <button className="remove" aria-label={`Delete ${serverLabel(s)}`} title="Stop this server and delete its folder" onClick={() => onStop(s.id)}>
                <TrashIcon />
              </button>
            </li>
          ))}
        </ul>
      </div>
    </>
  );
}
