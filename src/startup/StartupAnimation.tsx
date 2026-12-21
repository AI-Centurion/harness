// The start-up animation, over the app while it loads: Claude's mark gets a ring, turns into the Harness wheel, spins
// up and leaves to the right. Its timing is in src/styles/12-startup.css.
import { useState } from "react";
import mark from "../../src-tauri/icons/harness-mark.svg";
import claude from "../assets/claude.svg";
import { startedByUser } from "./startedByUser";

const reducedMotion = () => matchMedia("(prefers-reduced-motion: reduce)").matches;

export function StartupAnimation() {
  const [playing, setPlaying] = useState(() => startedByUser() && !reducedMotion());
  if (!playing) return null;
  return (
    <div className="startup" aria-hidden="true" onAnimationEnd={(e) => e.target === e.currentTarget && setPlaying(false)}>
      <svg className="startup-wheel" viewBox="0 0 261 261">
        {/* Centred by its rays, not its box, and sized so all twelve tips end inside the ring's solid band. */}
        <image className="startup-claude" href={claude} width="248" height="248" transform="translate(130.5 130.5) scale(1.003) translate(-122.5 -120)" />
        {/* The mark's own ring as a stroke, so it can be drawn round from the top. */}
        <circle className="startup-ring" cx="130.5" cy="130.5" r="119.126" strokeWidth="22.752" pathLength="1" transform="rotate(-90 130.5 130.5)" />
        <image className="startup-mark" href={mark} width="261" height="261" />
      </svg>
    </div>
  );
}
