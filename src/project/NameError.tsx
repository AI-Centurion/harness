export function NameError({ id, error }: { id: string; error: string | null }) {
  if (!error) return null;
  return (
    <p id={id} className="error">
      {error}
    </p>
  );
}
