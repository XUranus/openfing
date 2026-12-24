import { getCurrentWindow } from "@tauri-apps/api/window";
import type { MouseEvent } from "react";
import { isMac, isWindows } from "../utils/platform";

export default function TitleBar() {
  const win = getCurrentWindow();

  const runWindowAction = (action: () => Promise<void>) => {
    void action().catch((error) => {
      console.error("Window action failed:", error);
    });
  };

  const startWindowDrag = (event: MouseEvent<HTMLDivElement>) => {
    if (event.button !== 0 || event.detail > 1) return;
    runWindowAction(() => win.startDragging());
  };

  return (
    <div className="titlebar">
      {/* App brand — top-left of the title bar */}
      <div className="titlebar-brand" aria-label="OpenFing">
        <svg width={22} height={22} viewBox="0 0 512 512" fill="none" className="titlebar-brand-logo">
          <defs>
            <linearGradient id="titlebar-brand-bg" x1="0%" y1="0%" x2="100%" y2="100%">
              <stop offset="0%" stopColor="#38bdf8" />
              <stop offset="100%" stopColor="#3b82f6" />
            </linearGradient>
            <radialGradient id="titlebar-brand-r1" cx="50%" cy="50%" r="50%">
              <stop offset="0%" stopColor="#fff" stopOpacity="0.9" />
              <stop offset="100%" stopColor="#fff" stopOpacity="0" />
            </radialGradient>
            <radialGradient id="titlebar-brand-r2" cx="50%" cy="50%" r="50%">
              <stop offset="0%" stopColor="#fff" stopOpacity="0" />
              <stop offset="40%" stopColor="#fff" stopOpacity="0.5" />
              <stop offset="100%" stopColor="#fff" stopOpacity="0" />
            </radialGradient>
          </defs>
          <rect width="512" height="512" rx="108" fill="url(#titlebar-brand-bg)" />
          <circle cx="256" cy="256" r="150" fill="url(#titlebar-brand-r2)" />
          <circle cx="256" cy="256" r="80" fill="url(#titlebar-brand-r1)" />
          <circle cx="256" cy="256" r="24" fill="#fff" />
        </svg>
        <span>OpenFing</span>
      </div>

      {/* Drag region — click to drag, double-click to maximize */}
      <div
        className="titlebar-drag"
        data-tauri-drag-region
        onMouseDown={startWindowDrag}
        onDoubleClick={() => {
          if (!isMac) runWindowAction(() => win.toggleMaximize());
        }}
      />

      {/* macOS / Linux: window buttons aligned to the right */}
      {!isWindows && (
        <div className="titlebar-traffic">
          <button
            className="tl-btn tl-close"
            aria-label="Close"
            onMouseDown={(event) => event.stopPropagation()}
            onClick={() => runWindowAction(() => win.close())}
          >
            <svg viewBox="0 0 8 8">
              <line x1="1" y1="1" x2="7" y2="7" stroke="rgba(0,0,0,0.5)" strokeWidth="1.2" strokeLinecap="round" />
              <line x1="7" y1="1" x2="1" y2="7" stroke="rgba(0,0,0,0.5)" strokeWidth="1.2" strokeLinecap="round" />
            </svg>
          </button>
          <button
            className="tl-btn tl-minimize"
            aria-label="Minimize"
            onMouseDown={(event) => event.stopPropagation()}
            onClick={() => runWindowAction(() => win.minimize())}
          >
            <svg viewBox="0 0 8 8">
              <line x1="1" y1="4" x2="7" y2="4" stroke="rgba(0,0,0,0.5)" strokeWidth="1.2" strokeLinecap="round" />
            </svg>
          </button>
          <button
            className="tl-btn tl-maximize"
            aria-label="Maximize"
            onMouseDown={(event) => event.stopPropagation()}
            onClick={() => runWindowAction(() => win.toggleMaximize())}
          >
            <svg viewBox="0 0 8 8">
              <polyline
                points="1,5.5 4,2.5 7,5.5"
                fill="none" stroke="rgba(0,0,0,0.5)"
                strokeWidth="1.2" strokeLinecap="round" strokeLinejoin="round"
              />
            </svg>
          </button>
        </div>
      )}

      {/* Windows: standard window controls on the right */}
      {isWindows && (
        <div className="win-controls">
          <button
            className="win-btn win-minimize"
            aria-label="Minimize"
            onMouseDown={(event) => event.stopPropagation()}
            onClick={() => runWindowAction(() => win.minimize())}
          >
            <svg viewBox="0 0 10 10">
              <line x1="1" y1="5" x2="9" y2="5" stroke="currentColor" strokeWidth="1" />
            </svg>
          </button>
          <button
            className="win-btn win-maximize"
            aria-label="Maximize"
            onMouseDown={(event) => event.stopPropagation()}
            onClick={() => runWindowAction(() => win.toggleMaximize())}
          >
            <svg viewBox="0 0 10 10">
              <rect x="1.5" y="1.5" width="7" height="7" fill="none" stroke="currentColor" strokeWidth="1" />
            </svg>
          </button>
          <button
            className="win-btn win-close"
            aria-label="Close"
            onMouseDown={(event) => event.stopPropagation()}
            onClick={() => runWindowAction(() => win.close())}
          >
            <svg viewBox="0 0 10 10">
              <line x1="1" y1="1" x2="9" y2="9" stroke="currentColor" strokeWidth="1.2" />
              <line x1="9" y1="1" x2="1" y2="9" stroke="currentColor" strokeWidth="1.2" />
            </svg>
          </button>
        </div>
      )}
    </div>
  );
}
