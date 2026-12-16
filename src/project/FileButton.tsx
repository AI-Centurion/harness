export function FileButton({ label, nested, current, onOpen }: { label: string; nested: boolean; current: boolean; onOpen: () => void }) {
  return (
    <button className={nested ? "item file nested" : "item file"} aria-current={current ? "true" : undefined} onClick={onOpen}>
      <span className="label">{label}</span>
    </button>
  );
}
