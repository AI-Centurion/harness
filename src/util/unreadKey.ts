// Keys of what can turn blue: a session row, a queue item, a queue worker's row under Agents (`row` is a Row's key).
// `soleTarget` in App reads the session, item and worker keys back by splitting on the newlines.
export const unreadKey = {
  session: (row: string) => `s\n${row}`,
  item: (id: number) => `q\n${id}`,
  worker: (id: number) => `w\n${id}`,
};
