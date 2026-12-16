import { useEffect, useState } from "react";
import { invoke } from "../transport";
import { type FolderOptions } from "./folderOptions";

// The list's items, adding `item` unless it is on the list already, or is a folder already in the project's context.
// The folders location and its folders, loaded once, or why they could not be.
export function useFolderOptions() {
  const [options, setOptions] = useState<FolderOptions | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    invoke<FolderOptions>("folder_options").then(setOptions, (e) => setError(String(e)));
  }, []);
  return { options, error };
}
