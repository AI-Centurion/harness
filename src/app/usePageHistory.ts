import { type Dispatch, type MutableRefObject, type SetStateAction, useEffect } from "react";
import type { OpenArchived } from "../metrics";
import { mainPageKey, type MainPage } from "./mainPage";
import type { usePhoneDrawers } from "./usePhoneDrawers";

type PageHistoryInput = {
  pageHistory: ReturnType<typeof usePhoneDrawers>["pageHistory"];
  page: MainPage;
  briefNext: MutableRefObject<number | null>;
  archivedNext: MutableRefObject<OpenArchived | null>;
  viewLoading: MutableRefObject<string | null>;
  setSelectedId: Dispatch<SetStateAction<string | null>>;
  setView: Dispatch<SetStateAction<MainPage["view"]>>;
  setBriefId: Dispatch<SetStateAction<number | null>>;
  setShowBrief: Dispatch<SetStateAction<boolean>>;
  openArchived: (o: OpenArchived) => void;
  closeArchived: () => void;
};

// Gives the history stack of usePhoneDrawers the page the main pane shows, a new entry each time it changes, and the
// way to show an entry's page again on a step back or forward.
export function usePageHistory(p: PageHistoryInput) {
  p.pageHistory.pageNow.current = p.page;
  p.pageHistory.showPage.current = (page) => {
    // A saved view still being read must not replace the page stepped to.
    p.viewLoading.current = null;
    // A change of project or view opens briefNext and archivedNext (useQueueState) in place of the ones open now.
    if (page.project !== p.page.project || JSON.stringify(page.view) !== JSON.stringify(p.page.view)) {
      p.briefNext.current = page.brief;
      p.archivedNext.current = page.archived;
    }
    p.setSelectedId(page.project);
    p.setView(page.view);
    p.setBriefId(page.brief);
    p.setShowBrief(page.showBrief);
    if (page.archived) p.openArchived(page.archived);
    else p.closeArchived();
  };
  const key = mainPageKey(p.page);
  useEffect(() => p.pageHistory.pageChanged(), [key]);
}
