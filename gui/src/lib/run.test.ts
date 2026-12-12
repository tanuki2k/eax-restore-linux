import { describe, expect, it } from "vitest";
import type { RunSnapshot } from "./api";
import { progress, stepStates } from "./run";

const snap = (steps: { warned?: boolean }[], done = false): RunSnapshot => ({
  key: "k",
  steps: steps.map((s, i) => ({ title: `Step ${i + 1}`, details: [], warned: !!s.warned })),
  pending: null,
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

describe("progress with a plan", () => {
  const planned = (done: number, pending: number): RunSnapshot => ({
    ...snap(Array.from({ length: done }, () => ({}))),
    pending: Array.from({ length: pending }, (_, i) => `Later ${i}`),
  });
  it("counts the running step as half and never reaches one before the result", () => {
    expect(progress(planned(0, 5))).toBe(0);
    expect(progress(planned(1, 4))).toBeCloseTo(0.5 / 5);
    expect(progress(planned(5, 0))).toBeCloseTo(4.5 / 5);
  });
  it("never goes down as the plan is worked through", () => {
    let last = -1;
    for (let n = 0; n <= 7; n++) {
      const p = progress(planned(n, 7 - n));
      expect(p).toBeGreaterThanOrEqual(last);
      last = p;
    }
  });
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
