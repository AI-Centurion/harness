import { useEffect, useState } from "react";
import { invoke, isRemote } from "../transport";
import type { FolderPlace } from "./types";

// The places folders are added from, with their folders, and the commands that change them: adding a place with the
// Mac's folder picker (none on a phone, which has no picker), and creating a folder in a place, which gives its path.
export function useFolderPlaces() {
  const [places, setPlaces] = useState<FolderPlace[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const load = () => invoke<FolderPlace[]>("folder_places").then((p) => (setPlaces(p), setError(null)), (e) => setError(String(e)));
  useEffect(() => void load(), []);
  async function addPlace() {
    try {
      const path = await invoke<string | null>("pick_folder");
      if (!path) return;
      await invoke("add_folder_place", { path });
      await load();
    } catch (e) {
      setError(String(e));
    }
  }
  async function createFolder(location: string, name: string) {
    const path = await invoke<string>("create_folder", { location, name });
    void load();
    return path;
  }
  return { places, error, addPlace: isRemote ? undefined : addPlace, createFolder };
}
