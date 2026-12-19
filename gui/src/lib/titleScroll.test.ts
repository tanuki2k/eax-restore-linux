import { describe, expect, it } from "vitest";
import { DOTS_LEAD, FADE, HOLD, REST, SPEED, titleTimeline } from "./titleScroll";

describe("titleTimeline", () => {
  it("moves at the same pace whatever the overflow", () => {
    for (const shift of [5, 20, 108, 400]) {
      const t = titleTimeline(shift);
      const runMs = (t.arrives - t.moves) * t.total;
      expect(shift / (runMs / 1000)).toBeCloseTo(SPEED, 5);
    }
  });

  it("keeps the same rest, hold and fades for every overflow", () => {
    for (const shift of [5, 30, 400]) {
      const t = titleTimeline(shift);
      expect(t.moves * t.total).toBeCloseTo(REST, 5);
      expect((t.fadeStarts - t.arrives) * t.total).toBeCloseTo(HOLD, 5);
      expect((t.faded - t.fadeStarts) * t.total).toBeCloseTo(FADE, 5);
      expect((1 - t.faded) * t.total).toBeCloseTo(FADE, 5);
    }
  });

  it("has the ellipsis gone before the last of the name slides under it", () => {
    for (const shift of [40, 120, 400]) {
      const t = titleTimeline(shift, 24);
      const pxLeft = ((t.arrives - t.ellipsisGone) * t.total * SPEED) / 1000;
      expect(pxLeft).toBeCloseTo(24, 5);
    }
    // A name only a little too long has less than that to travel, so the ellipsis goes as it starts to move.
    const short = titleTimeline(10, 24);
    expect(short.ellipsisGone).toBeLessThanOrEqual(short.arrives);
  });

  it("brings the ellipsis back just before the name resets, not on the same frame", () => {
    for (const shift of [5, 30, 400]) {
      const t = titleTimeline(shift);
      expect((t.faded - t.ellipsisBack) * t.total).toBeCloseTo(DOTS_LEAD, 5);
    }
  });

  it("puts the stages in order and ends at 1", () => {
    for (const shift of [1, 30, 400]) {
      const t = titleTimeline(shift);
      const order = [0, t.moves, t.ellipsisGoes, t.ellipsisGone, t.arrives, t.fadeStarts, t.ellipsisBack, t.faded, 1];
      expect(order).toEqual([...order].sort((a, b) => a - b));
      expect(t.ellipsisGoes).toBeGreaterThanOrEqual(t.moves);
    }
  });
});
