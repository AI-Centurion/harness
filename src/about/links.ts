import { type MouseEvent } from "react";
import { invoke } from "../transport";

export const REPO = "https://github.com/AI-Centurion/harness";
export const openLink = (e: MouseEvent<HTMLAnchorElement>) => (e.preventDefault(), invoke("open_url", { url: e.currentTarget.href }).catch(() => {}));
