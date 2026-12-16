import { useState } from "react";

export const MIN_HEIGHT = 120;
// The chat's height under the queue, dragged by its top edge or its header and kept; null for half the column.
export function useChatHeight() {
  const key = "chatHeight";
  const [height, setHeight] = useState<number | null>(() => Number(localStorage.getItem(key)) || null);
  const save = () => height && localStorage.setItem(key, String(height));
  return { height, setHeight, save };
}
