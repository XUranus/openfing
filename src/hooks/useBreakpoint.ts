import { useSyncExternalStore } from "react";

export type Breakpoint = "mobile" | "tablet" | "desktop";

function getBreakpoint(): Breakpoint {
  if (typeof window === "undefined") return "desktop";
  const w = window.innerWidth;
  if (w < 640) return "mobile";
  if (w < 1024) return "tablet";
  return "desktop";
}

/** Minimum width at which a column with the given priority is visible. */
export const PRIORITY_MIN_WIDTH: Record<number, number> = {
  1: 0,     // always visible
  2: 640,   // tablet+
  3: 1024,  // desktop
};

function subscribe(callback: () => void): () => void {
  window.addEventListener("resize", callback);
  return () => window.removeEventListener("resize", callback);
}

/**
 * Reactive breakpoint hook — re-renders only when the breakpoint changes.
 * Uses `useSyncExternalStore` for tear-free reads in concurrent mode.
 */
export function useBreakpoint(): Breakpoint {
  return useSyncExternalStore(subscribe, getBreakpoint, () => "desktop" as Breakpoint);
}

/**
 * Filter an array of items that have a `priority` field,
 * keeping only those visible at the current breakpoint.
 */
export function filterByPriority<T extends { priority?: number }>(
  items: T[],
  breakpoint: Breakpoint,
): T[] {
  const minWidth = breakpoint === "mobile" ? 0 : breakpoint === "tablet" ? 640 : 1024;
  return items.filter((item) => {
    const p = item.priority ?? 1;
    const required = PRIORITY_MIN_WIDTH[p] ?? 1024;
    return minWidth >= required;
  });
}
