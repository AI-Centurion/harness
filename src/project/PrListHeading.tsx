// A group's heading in the list of pull requests: its name, how many it holds and a line to the panel's right edge.
export function PrListHeading({ text, count }: { text: string; count: number }) {
  return (
    <li className="item pr-list-heading">
      <span className="label" title={text}>{text}</span>
      <span className="pr-list-count">{count}</span>
    </li>
  );
}
