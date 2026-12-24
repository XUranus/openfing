import { useEffect, useRef, useState, type ReactNode } from "react";
import { RefreshCw } from "lucide-react";
import { useTranslation } from "../i18n";
import { isAndroid } from "../utils/platform";

interface PullToRefreshProps {
  onRefresh: () => Promise<unknown> | unknown;
  children: ReactNode;
  enabled?: boolean;
}

const THRESHOLD = 64;
const MAX_PULL = 112;

/**
 * Touch-based pull-to-refresh for Android (and mobile previews).
 * Listens on the nearest `.content` scroll container; only engages when it is
 * scrolled to the very top. On desktop this component renders children as-is.
 */
export default function PullToRefresh({
  onRefresh,
  children,
  enabled = isAndroid,
}: PullToRefreshProps) {
  const { t } = useTranslation();
  const rootRef = useRef<HTMLDivElement>(null);
  const [pull, setPull] = useState(0);
  const [refreshing, setRefreshing] = useState(false);
  const refreshingRef = useRef(false);
  const refreshHandlerRef = useRef(onRefresh);
  refreshHandlerRef.current = onRefresh;

  useEffect(() => {
    if (!enabled) return;
    const root = rootRef.current;
    if (!root) return;
    const scroller = (root.closest(".content") as HTMLElement | null) ?? root;

    let startY = 0;
    let touching = false;
    let distance = 0;

    const atTop = () => scroller === root || scroller.scrollTop <= 0;

    const onStart = (event: TouchEvent) => {
      if (refreshingRef.current || !atTop()) {
        touching = false;
        return;
      }
      startY = event.touches[0]?.clientY ?? 0;
      touching = true;
      distance = 0;
    };

    const onMove = (event: TouchEvent) => {
      if (!touching || refreshingRef.current) return;
      if (!atTop()) {
        touching = false;
        distance = 0;
        setPull(0);
        return;
      }
      const dy = (event.touches[0]?.clientY ?? startY) - startY;
      if (dy <= 0) {
        if (distance !== 0) {
          distance = 0;
          setPull(0);
        }
        return;
      }
      // Resistance curve: feels responsive at first, gets stiffer further down.
      distance = Math.min(MAX_PULL, dy * 0.55);
      setPull(distance);
      if (event.cancelable) event.preventDefault();
    };

    const finish = async () => {
      if (!touching) return;
      touching = false;
      if (distance >= THRESHOLD) {
        refreshingRef.current = true;
        setRefreshing(true);
        setPull(THRESHOLD);
        try {
          await refreshHandlerRef.current();
        } finally {
          refreshingRef.current = false;
          setRefreshing(false);
          distance = 0;
          setPull(0);
        }
      } else {
        distance = 0;
        setPull(0);
      }
    };

    scroller.addEventListener("touchstart", onStart, { passive: true });
    scroller.addEventListener("touchmove", onMove, { passive: false });
    scroller.addEventListener("touchend", finish);
    scroller.addEventListener("touchcancel", finish);
    return () => {
      scroller.removeEventListener("touchstart", onStart);
      scroller.removeEventListener("touchmove", onMove);
      scroller.removeEventListener("touchend", finish);
      scroller.removeEventListener("touchcancel", finish);
    };
  }, [enabled]);

  const progress = Math.min(1, pull / THRESHOLD);
  const showIndicator = enabled && (pull > 0 || refreshing);
  const label = refreshing
    ? t("common.refreshing")
    : pull >= THRESHOLD
      ? t("common.releaseToRefresh")
      : t("common.pullToRefresh");

  return (
    <div ref={rootRef} className="ptr-root">
      {enabled && (
        <div
          className={`ptr-indicator ${refreshing ? "is-refreshing" : ""}`}
          style={{
            opacity: showIndicator ? Math.max(0.25, progress) : 0,
            transform: `translate(-50%, ${Math.min(pull, THRESHOLD) - 56}px)`,
          }}
          aria-hidden={!showIndicator}
        >
          <RefreshCw
            size={16}
            className={refreshing ? "spin" : ""}
            style={refreshing ? undefined : { transform: `rotate(${progress * 180}deg)` }}
          />
          <span>{label}</span>
        </div>
      )}
      {children}
    </div>
  );
}
