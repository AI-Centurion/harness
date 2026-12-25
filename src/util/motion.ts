// Whether the user asked the system for less motion. Where `matchMedia` is missing (tests), motion is allowed.
export const reducedMotion = () => globalThis.matchMedia?.("(prefers-reduced-motion: reduce)").matches ?? false;

// How the queue scrolls when it moves by itself: animated, unless the user asked for less motion.
export const autoScrollBehavior = (): ScrollBehavior => (reducedMotion() ? "auto" : "smooth");
