import { describe, expect, it } from "vitest";
import { dismiss, dismissed, offered, sizeText } from "./update";

const store = (initial: Record<string, string> = {}) => {
  const data = { ...initial };
  return { getItem: (k: string) => data[k] ?? null, setItem: (k: string, v: string) => void (data[k] = v) };
};

describe("offered", () => {
  it("offers a build that hasn't been dismissed", () => {
    expect(offered("12", "")).toBe(true);
    expect(offered("12", "11")).toBe(true);
    expect(offered("1.0.1", "1.0.0")).toBe(true);
  });
  it("offers nothing when there is no newer build or it was dismissed", () => {
    expect(offered(null, "")).toBe(false);
    expect(offered("12", "12")).toBe(false);
    expect(offered("1.0.1", "1.0.1")).toBe(false);
  });
});

describe("dismissal", () => {
  it("is remembered per build, so a newer one is offered again", () => {
    const s = store();
    expect(dismissed(s)).toBe("");
    dismiss(s, "12");
    expect(dismissed(s)).toBe("12");
    expect(offered("13", dismissed(s))).toBe(true);
  });
  it("copes with storage that throws", () => {
    const broken = {
      getItem: () => {
        throw new Error("no");
      },
      setItem: () => {
        throw new Error("no");
      },
    };
    expect(dismissed(broken)).toBe("");
    expect(() => dismiss(broken, "12")).not.toThrow();
  });
});

describe("sizeText", () => {
  it("shows the share downloaded, or just the amount without a total", () => {
    expect(sizeText(9_400_000, 15_100_000)).toBe("9.4 of 15.1 MB");
    expect(sizeText(9_400_000, null)).toBe("9.4 MB");
  });
});
