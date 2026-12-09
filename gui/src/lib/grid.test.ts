import { describe, expect, it } from "vitest";
import { wholeColumns } from "./grid";

describe("wholeColumns", () => {
  it("fits as many columns as the minimum width allows, each a whole number of pixels", () => {
    // 5 columns would need 5*190 + 4*18 = 1022 pixels, so 1000 holds four.
    const { count, width } = wholeColumns(1000, 190, 18)!;
    expect(count).toBe(4);
    expect(Number.isInteger(width)).toBe(true);
    expect(width).toBeGreaterThanOrEqual(190);
    expect(count * width + (count - 1) * 18).toBeLessThanOrEqual(1000);
  });
  it("leaves less than a pixel per column unused", () => {
    const { count, width } = wholeColumns(1000, 190, 18)!;
    expect(1000 - (count * width + (count - 1) * 18)).toBeLessThan(count);
  });
  it("always gives at least one column, even in a window narrower than the minimum", () => {
    expect(wholeColumns(120, 190, 18)).toEqual({ count: 1, width: 120 });
  });
  it("gives nothing for a width that isn't known yet", () => {
    expect(wholeColumns(0, 190, 18)).toBeNull();
    expect(wholeColumns(Number.NaN, 190, 18)).toBeNull();
  });
});
