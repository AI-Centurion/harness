// Scrolls `list` so its line marked `data-first-unread` is at the top; false, leaving it as it was, when none is.
export function scrollToFirstUnread(list: HTMLElement) {
  const line = list.querySelector("[data-first-unread]");
  if (!line) return false;
  list.scrollTop += line.getBoundingClientRect().top - list.getBoundingClientRect().top;
  return true;
}
