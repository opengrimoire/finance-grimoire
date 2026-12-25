import { cubicOut } from "svelte/easing";
import type { TransitionConfig } from "svelte/transition";

/** Time that a panel takes to open, in milliseconds. */
const PANEL_TIME = 160;

/** Opens a panel to its width. It appears at once when the system asks for reduced motion. */
export function widen(element: HTMLElement): TransitionConfig {
  const width = element.offsetWidth;
  const isReduced = matchMedia("(prefers-reduced-motion: reduce)").matches;
  return {
    duration: isReduced ? 0 : PANEL_TIME,
    easing: cubicOut,
    css: (part) => `width: ${String(part * width)}px; min-width: 0`,
  };
}
