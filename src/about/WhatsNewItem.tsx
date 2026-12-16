import { kindOf } from "./releaseKinds";

// Its prefix picks the icon.
const KIND_ICONS = {
  bug: { label: "Bug fix", d: "M4 4l1 1M8 4L7 5M3 7h6M6 5v6M4 9l-1 1M8 9l1 1M4.5 5h3a1 1 0 011 1v2a2.5 2.5 0 01-5 0V6a1 1 0 011-1z" },
  feature: { label: "Feature", d: "M6 1.5l1.3 3 3.2.3-2.4 2.1.7 3.1L6 8.4 3.2 10l.7-3.1L1.5 4.8l3.2-.3z" },
  chore: { label: "Chore", d: "M6 4a2 2 0 100 4 2 2 0 000-4zM6 1.5v1.5M6 9v1.5M1.5 6H3M9 6h1.5M2.8 2.8l1 1M8.2 8.2l1 1M2.8 9.2l1-1M8.2 3.8l1-1" },
};
export function WhatsNewItem({ item }: { item: string }) {
  const k = kindOf(item);
  if (!k) return null;
  const { label, d } = KIND_ICONS[k.kind];
  return (
    <li className={`whats-new-item whats-new-${k.kind}`}>
      <svg viewBox="0 0 12 12" width="14" height="14" fill="none" stroke="currentColor" strokeWidth="1.2" strokeLinecap="round" strokeLinejoin="round" role="img" aria-label={label}>
        <title>{label}</title>
        <path d={d} />
      </svg>
      <span>{k.text}</span>
    </li>
  );
}
