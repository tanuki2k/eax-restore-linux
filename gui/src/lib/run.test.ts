import { describe, expect, it } from "vitest";
import type { RunSnapshot } from "./api";
import { progress, stepStates } from "./run";

const snap = (steps: { warned?: boolean }[], done = false): RunSnapshot => ({
  key: "k",
  steps: steps.map((s, i) => ({ title: `Step ${i + 1}`, details: [], warned: !!s.warned })),
  notes: [],
  question: null,
  result: done ? { ok: true, title: "Done", next: [], settings: [], lines: [], log: null } : null,
});

describe("stepStates", () => {
  it("has the last step running until there is a result", () => {
    expect(stepStates(snap([{}, {}, {}]))).toEqual(["done", "done", "running"]);
  });
  it("has every step done once there is a result", () => {
    expect(stepStates(snap([{}, {}], true))).toEqual(["done", "done"]);
  });
  it("does not tick a step that warned as done", () => {
    expect(stepStates(snap([{ warned: true }, {}, {}]))).toEqual(["warned", "done", "running"]);
    expect(stepStates(snap([{}, { warned: true }], true))).toEqual(["done", "warned"]);
  });
  it("is empty with no steps", () => expect(stepStates(snap([]))).toEqual([]));
});

describe("progress", () => {
  it("is zero before any step and one when finished", () => {
    expect(progress(snap([]))).toBe(0);
    expect(progress(snap([{}, {}], true))).toBe(1);
    expect(progress(snap([], true))).toBe(1);
  });
  it("never goes down as steps arrive, and stays under one until the result", () => {
    let last = -1;
    for (let n = 0; n <= 40; n++) {
      const p = progress(snap(Array.from({ length: n }, () => ({}))));
      expect(p).toBeGreaterThanOrEqual(last);
      expect(p).toBeLessThan(1);
      last = p;
    }
  });
});
