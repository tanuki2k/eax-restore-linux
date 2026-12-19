/** A card title too long for its box scrolls into view while the pointer or focus is on the card. */

export const SPEED = 45; // px a second, whatever the overflow
export const REST = 400; // ms at the start before it moves
export const HOLD = 1200; // ms on the end of the name
export const FADE = 120; // ms each way, out at the end and back in at the start
export const DOTS_LEAD = 30; // ms before the reset that the ellipsis starts coming back
export const DOTS_OUT = 120; // ms the ellipsis takes to fade out as the end of the name nears

/**
 * When each stage of one pass happens, as a share of the pass. Times are real, so the pace and the pauses never depend on the length.
 * `cover` is how wide the ellipsis and its gradient are: it has to be gone before the last `cover` px of the name slide under it.
 */
export function titleTimeline(shift: number, cover = 0) {
  const run = (shift / SPEED) * 1000;
  const total = REST + run + HOLD + 2 * FADE;
  const at = (ms: number) => ms / total;
  const gone = Math.min(REST + run, Math.max(REST + DOTS_OUT, REST + run - (cover / SPEED) * 1000));
  const goes = Math.max(REST, gone - DOTS_OUT);
  return {
    total,
    moves: at(REST),
    arrives: at(REST + run),
    ellipsisGoes: at(goes),
    ellipsisGone: at(gone),
    fadeStarts: at(REST + run + HOLD),
    // The ellipsis ramps up as the title finishes fading out, so it is already on, gradient and all, when the name comes back.
    ellipsisBack: at(REST + run + HOLD + FADE - DOTS_LEAD),
    faded: at(REST + run + HOLD + FADE),
  };
}

export function titleScroll(node: HTMLElement) {
  const card = node.closest<HTMLElement>(".card") ?? node;
  const name = node.firstElementChild as HTMLElement | null;
  const more = node.querySelector<HTMLElement>(".more");
  let running: Animation[] = [];
  let swap: ReturnType<typeof setTimeout> | undefined;

  function stop() {
    clearTimeout(swap);
    running.forEach((a) => a.cancel());
    running = [];
    delete node.dataset.scroll;
  }

  function start() {
    stop();
    if (!name || !more || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    // Measured while it is still plain text, so the ellipsis has done its usual work.
    const shift = node.scrollWidth - node.clientWidth;
    if (shift <= 0) return;
    // The ellipsis is measured while shown, in the same frame, so it never paints.
    node.dataset.scroll = "";
    const cover = more.offsetWidth;
    delete node.dataset.scroll;
    // The browser's own ellipsis stops a glyph short of the edge, mine sits flush, so they never line up. Swapping while the name
    // stands still would show the dots jump; waiting for the name to start moving hides it.
    swap = setTimeout(() => (node.dataset.scroll = ""), REST);
    const t = titleTimeline(shift, cover);
    const opts: KeyframeAnimationOptions = { duration: t.total, iterations: Infinity, easing: "linear" };
    // Animations on different elements get their start time one by one, a frame or two apart in WebKit, which put the ellipsis
    // behind the name. Giving all three the same start time keeps them in step.
    const t0 = document.timeline.currentTime;
    const go = (el: Element, frames: Keyframe[]) => {
      const a = el.animate(frames, opts);
      if (t0 !== null) a.startTime = t0;
      running.push(a);
    };
    go(name, [
      { transform: "translateX(0)", offset: 0 },
      { transform: "translateX(0)", offset: t.moves },
      { transform: `translateX(${-shift}px)`, offset: t.arrives },
      { transform: `translateX(${-shift}px)`, offset: t.faded },
      { transform: "translateX(0)", offset: t.faded },
      { transform: "translateX(0)", offset: 1 },
    ]);
    go(node, [
      { opacity: 1, offset: 0 },
      { opacity: 1, offset: t.fadeStarts },
      { opacity: 0, offset: t.faded },
      { opacity: 1, offset: 1 },
    ]);
    go(more, [
      { opacity: 1, offset: 0 },
      { opacity: 1, offset: t.ellipsisGoes },
      { opacity: 0, offset: t.ellipsisGone },
      { opacity: 0, offset: t.ellipsisBack },
      { opacity: 1, offset: t.faded },
      { opacity: 1, offset: 1 },
    ]);
  }

  const leave = (e: Event) => {
    const to = (e as FocusEvent).relatedTarget as Node | null;
    if (e.type === "focusout" && to && card.contains(to)) return;
    stop();
  };
  const enter = () => start();
  card.addEventListener("mouseenter", enter);
  card.addEventListener("focusin", enter);
  card.addEventListener("mouseleave", leave);
  card.addEventListener("focusout", leave);
  // A resized card has a different overflow, so a pass in progress starts again with the new one.
  const watch = new ResizeObserver(() => {
    if (running.length) start();
  });
  watch.observe(node);
  return {
    destroy() {
      stop();
      watch.disconnect();
      card.removeEventListener("mouseenter", enter);
      card.removeEventListener("focusin", enter);
      card.removeEventListener("mouseleave", leave);
      card.removeEventListener("focusout", leave);
    },
  };
}
