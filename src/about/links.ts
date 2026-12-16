import { type MouseEvent } from "react";
import { invoke } from "../transport";

export const REPO = "https://github.com/codeallthethingz/harness-harness";
export const openLink = (e: MouseEvent<HTMLAnchorElement>) => (e.preventDefault(), invoke("open_url", { url: e.currentTarget.href }).catch(() => {}));
