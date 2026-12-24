import { Fragment, useCallback, useEffect, useRef, useState, type ReactNode, type UIEvent } from "react";
import { computeVirtualWindow } from "../lib/virtualList";

export interface VirtualListProps<T> {
  items: readonly T[];
  itemHeight: number;
  gap?: number;
  overscan?: number;
  className?: string;
  innerClassName?: string;
  /** Changing this key scrolls back to the top (e.g. tab switch or search change). */
  resetKey?: string | number;
  /** A new object scrolls to this row instead (a link that leads to it); null: back to the top. */
  reveal?: { index: number } | null;
  /** Initial fallback height (px) used before layout measurement completes. */
  fallbackHeight?: number;
  getKey: (item: T, index: number) => string | number;
  renderItem: (item: T, index: number) => ReactNode;
  empty?: ReactNode;
}

/**
 * Lightweight zero-dependency windowed scroll list for long editor/save lists (LCH-I-03).
 * Quantizes scroll state by row stride so pixel scrolling within a single row causes zero
 * React re-renders, while mounting only the visible slice plus overscan.
 */
export function VirtualList<T>({
  items,
  itemHeight,
  gap = 0,
  overscan = 6,
  className,
  innerClassName,
  resetKey,
  reveal,
  fallbackHeight = 480,
  getKey,
  renderItem,
  empty,
}: VirtualListProps<T>) {
  const containerRef = useRef<HTMLDivElement>(null);
  const stride = Math.max(1, itemHeight) + Math.max(0, gap);
  const [firstRow, setFirstRow] = useState(0);
  const [viewportHeight, setViewportHeight] = useState(fallbackHeight);

  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;
    const measure = () => {
      const h = el.clientHeight;
      if (h > 0) setViewportHeight((prev) => (prev === h ? prev : h));
    };
    measure();
    if (typeof ResizeObserver !== "undefined") {
      const ro = new ResizeObserver(measure);
      ro.observe(el);
      return () => ro.disconnect();
    }
    window.addEventListener("resize", measure);
    return () => window.removeEventListener("resize", measure);
  }, []);

  useEffect(() => {
    const el = containerRef.current;
    // The row in the middle of the list, as far as the ends allow.
    const top = reveal ? Math.max(0, reveal.index * stride - ((el?.clientHeight ?? 0) - itemHeight) / 2) : 0;
    if (el) el.scrollTop = top;
    setFirstRow(Math.floor((el?.scrollTop ?? 0) / stride));
  }, [resetKey, reveal]);

  const onScroll = useCallback(
    (e: UIEvent<HTMLDivElement>) => {
      const nextRow = Math.max(0, Math.floor(e.currentTarget.scrollTop / stride));
      setFirstRow((prev) => (prev === nextRow ? prev : nextRow));
    },
    [stride],
  );

  const win = computeVirtualWindow({
    totalCount: items.length,
    scrollTop: firstRow * stride,
    viewportHeight,
    itemHeight,
    gap,
    overscan,
  });

  const visible: ReactNode[] = [];
  for (let i = win.start; i < win.end; i++) {
    const item = items[i];
    visible.push(<Fragment key={getKey(item, i)}>{renderItem(item, i)}</Fragment>);
  }

  return (
    <div ref={containerRef} className={className} onScroll={onScroll}>
      {items.length === 0 ? (
        empty ?? null
      ) : (
        <div
          className={innerClassName}
          style={{ paddingTop: win.paddingTop, paddingBottom: win.paddingBottom }}
        >
          {visible}
        </div>
      )}
    </div>
  );
}
