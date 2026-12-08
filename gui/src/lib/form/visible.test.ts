import { describe, expect, it } from "vitest";
import { keeps } from "./visible";

const ctx = (over: object = {}) => ({ game: { eax: {} }, saved: { eax: {} }, errors: {}, reveal: null, ...over });

describe("keeps", () => {
  it("leaves an empty, untouched field folded", () => {
    expect(keeps(ctx(), ["eax", "fix"])).toBe(false);
  });

  it("never folds a value, a change, a problem or what's being revealed", () => {
    const path = ["eax", "fix"];
    expect(keeps(ctx({ game: { eax: { fix: "x" } }, saved: { eax: { fix: "x" } } }), path)).toBe(true);
    expect(keeps(ctx({ saved: { eax: { fix: "was here" } } }), path)).toBe(true);
    expect(keeps(ctx({ errors: { '["eax","fix"]': "bad" } }), path)).toBe(true);
    expect(keeps(ctx({ reveal: ["eax", "fix"] }), path)).toBe(true);
    expect(keeps(ctx({ errors: { '["eax","fix",0]': "bad" } }), path)).toBe(true);
  });
});
