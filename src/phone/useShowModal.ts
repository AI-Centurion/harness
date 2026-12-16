import { useEffect, type RefObject } from "react";

export function useShowModal(show: boolean, dialog: RefObject<HTMLDialogElement | null>) {
  useEffect(() => {
    if (show) dialog.current?.showModal();
  }, [show]);
}
