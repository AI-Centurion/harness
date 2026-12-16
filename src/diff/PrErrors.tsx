export function PrErrors({ errors }: { errors: (string | null)[] }) {
  return <>{errors.map((e, i) => e && <p key={i} className="error">{e}</p>)}</>;
}
