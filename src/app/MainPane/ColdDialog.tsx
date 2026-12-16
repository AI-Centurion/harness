import { useEffect, useState } from "react";
import { coldAsk, coldListeners } from "../../util";
import { ColdWarning } from "./ColdWarning";

// Cancel comes first, so Enter on opening does not send.
export function ColdDialog() {
  const [, render] = useState(0);
  useEffect(() => {
    const l = () => render((n) => n + 1);
    coldListeners.add(l);
    return () => void coldListeners.delete(l);
  }, []);
  const ask = coldAsk;
  return ask && <ColdWarning key={ask.id} cold={ask.cold} answer={ask.answer} />;
}
