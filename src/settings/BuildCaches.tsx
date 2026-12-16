const gb = (bytes: number) => `${(bytes / 1e9).toFixed(1)} GB`;

// How much disk the working trees' build caches take, in all and per tree; nothing when there are none.
export function BuildCaches({ caches }: { caches: { slot: string; bytes: number }[] | null }) {
  if (!caches?.length) return null;
  const total = caches.reduce((sum, c) => sum + c.bytes, 0);
  return (
    <p className="muted build-caches">
      Build caches take {gb(total)} ({caches.map((c) => `${c.slot} ${gb(c.bytes)}`).join(", ")}). The caches of free
      working trees are cleared when free disk space falls below 10 GB.
    </p>
  );
}
