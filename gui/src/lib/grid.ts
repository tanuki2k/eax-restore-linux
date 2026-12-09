/**
 * Columns for a poster grid, each a whole number of pixels wide. With `1fr` columns the widths come out
 * fractional, and WebKit rounds a fractional card edge differently while a hover lifts it, so the right
 * edge flashes. Whole widths leave nothing to round; the few spare pixels go unused at the right.
 */
export function wholeColumns(available: number, min: number, gap: number): { count: number; width: number } | null {
  if (!Number.isFinite(available) || available <= 0) return null;
  const count = Math.max(1, Math.floor((available + gap) / (min + gap)));
  return { count, width: Math.floor((available - (count - 1) * gap) / count) };
}

/** Svelte action: sizes the grid's columns with `wholeColumns` now and whenever its width changes. */
export function wholeGrid(node: HTMLElement, opts: { min: number; gap: number }) {
  const apply = () => {
    const cols = wholeColumns(node.clientWidth, opts.min, opts.gap);
    node.style.gridTemplateColumns = cols ? `repeat(${cols.count}, ${cols.width}px)` : "";
  };
  const watch = new ResizeObserver(apply);
  watch.observe(node);
  apply();
  return { destroy: () => watch.disconnect() };
}
