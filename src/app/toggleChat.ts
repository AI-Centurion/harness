// What Cmd+Shift+C does: the same as the chat's own buttons. Embedded in the queue column, the chat shows when it is
// unfolded and, in the narrow layout, the queue drawer is open; otherwise it is the separate drawer.
export type ChatToggle = {
  on: boolean;
  embedded: boolean;
  narrow: boolean;
  queueOpen: boolean;
  drawerOpen: boolean;
  setDrawerOpen: (open: boolean) => void;
  fold: { open: boolean; toggle: () => void; show: () => void };
  openQueue: () => void;
};

export function toggleChat(c: ChatToggle) {
  if (!c.on) return;
  if (!c.embedded) return c.setDrawerOpen(!c.drawerOpen);
  if (c.fold.open && (!c.narrow || c.queueOpen)) return c.fold.toggle();
  if (c.narrow) c.openQueue();
  c.fold.show();
}
