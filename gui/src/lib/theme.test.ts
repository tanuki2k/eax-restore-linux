import { describe, expect, it } from "vitest";
import { SYSTEM, loadChoice, resolveTheme, saveChoice } from "./theme";

const store = (initial: Record<string, string> = {}) => {
  const data = { ...initial };
  return {
    getItem: (k: string) => data[k] ?? null,
    setItem: (k: string, v: string) => void (data[k] = v),
    data,
  };
};

describe("loadChoice", () => {
  it("is the default look when nothing is saved or the saved theme is unknown", () => {
    expect(loadChoice(store())).toBe("brass");
    expect(loadChoice(store({ "eax-theme": "no-such-theme" }))).toBe("brass");
  });
  it("gives back a saved theme or the follow-system choice", () => {
    expect(loadChoice(store({ "eax-theme": "nord" }))).toBe("nord");
    expect(loadChoice(store({ "eax-theme": SYSTEM }))).toBe(SYSTEM);
  });
  it("copes with storage that throws", () => {
    const broken = { getItem: () => { throw new Error("denied"); }, setItem: () => { throw new Error("denied"); } };
    expect(loadChoice(broken)).toBe("brass");
    expect(() => saveChoice(broken, "nord")).not.toThrow();
  });
});

describe("saveChoice", () => {
  it("keeps the choice", () => {
    const s = store();
    saveChoice(s, "dracula");
    expect(s.data["eax-theme"]).toBe("dracula");
  });
});

describe("resolveTheme", () => {
  it("uses a chosen theme as it is", () => {
    expect(resolveTheme("nord", false)).toBe("nord");
  });
  it("follows the system: the default look in the dark, Profiler Light in the light", () => {
    expect(resolveTheme(SYSTEM, true)).toBe("brass");
    expect(resolveTheme(SYSTEM, false)).toBe("profiler-light");
  });
});
