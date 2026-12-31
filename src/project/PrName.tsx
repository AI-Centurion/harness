// A pull request's name on one line: too long for the row, it loses its middle, so the end, which tells two alike
// names apart, stays readable. A screen reader gets it whole.
export function PrName({ name }: { name: string }) {
  const letters = [...name];
  const endLength = Math.min(16, Math.floor(letters.length / 2));
  return (
    <span className="pr-name" title={name}>
      <span className="sr-only">{name}</span>
      <span className="pr-name-start" aria-hidden="true">{letters.slice(0, letters.length - endLength).join("")}</span>
      <span className="pr-name-end" aria-hidden="true">{letters.slice(letters.length - endLength).join("")}</span>
    </span>
  );
}
