export const Counts = ({ f }: { f: { add: number; del: number } }) => (
  <span className="counts">
    <span className="added">+{f.add}</span> <span className="removed">−{f.del}</span>
  </span>
);
