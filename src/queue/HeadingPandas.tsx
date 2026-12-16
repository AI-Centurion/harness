import { type FullLimits, MEMORY_SHORT, type PandaMark, SadPanda } from "../util";

// Each limit's sad panda: its mark, and its hover text from the number allowed.
const LIMIT_PANDAS: [keyof FullLimits, PandaMark, (n: number) => string][] = [
  ["agents", "robot", (n) => `All ${n} workers busy`],
  ["wip", "wip", (n) => `All ${n} of this project's workers busy`],
  ["trees", "folder", (n) => `All ${n} working trees in use`],
];

// A heading's sad pandas: one for each limit in `full` that keeps an item from starting, and one while macOS memory
// pressure holds back every start, which the heading says once rather than on each row.
export function HeadingPandas({ full, memory }: { full: FullLimits | null; memory: boolean }) {
  const pandas = LIMIT_PANDAS.flatMap(([key, mark, title]) => {
    const limit = full?.[key];
    return limit ? [<SadPanda key={key} mark={mark} title={title(limit[1])} />] : [];
  });
  if (memory) pandas.push(<SadPanda key="memory" mark="memory" title={MEMORY_SHORT} />);
  return pandas.length > 0 ? <span className="queue-pandas">{pandas}</span> : null;
}
