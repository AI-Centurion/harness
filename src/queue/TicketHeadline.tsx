import { type ReactNode } from "react";
import { itemTitle, type QueueItem } from "../util";
import { AutomergeFlame } from "./AutomergeFlame";

// A ticket's number and title, on one line, with its marks between them.
export function TicketHeadline({ item, marks }: { item: QueueItem; marks?: ReactNode }) {
  return (
    <>
      <span className="ticket-number">T{item.id}</span> {marks}
      <AutomergeFlame item={item} />
      {itemTitle(item)}
    </>
  );
}
