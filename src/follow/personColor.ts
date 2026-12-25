import { type CSSProperties } from "react";

// A hue far from those of the people before; Harness's themes are dark and light, so the lightness suits both.
export const personColor = (color: number) => `hsl(${Math.round(210 + color * 137.5) % 360} 75% 55%)`;
export const personStyle = (color: number) => ({ "--person": personColor(color) }) as CSSProperties;
