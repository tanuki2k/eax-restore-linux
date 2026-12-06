import { describe, expect, it } from "vitest";
import { browserPick, canAdvance, canCancel, canSend, canSubmit, canTick, needsNotes, ready, route, summary, type SubmitCheck, type SubmitNeeds } from "./submit";

const check = (over: Partial<SubmitCheck> = {}): SubmitCheck => ({ id: "q4", name: "Quake 4", errors: [], findings: [], ...over });
const finding = { where: "/notes/0", value: "/home/zed/x", why: "contains your home folder" };
const needs = (over: Partial<SubmitNeeds> = {}): SubmitNeeds => ({ gh: true, login: "sam", jq: true, upstream: "a/b", base: "dev", ...over });

describe("which profiles can go", () => {
  it("a profile with errors cannot be ticked", () => {
    expect(canTick(check({ errors: ["x"] }))).toBe(false);
    expect(canTick(check())).toBe(true);
  });
  it("a finding must be acknowledged before the profile is ready", () => {
    expect(ready(check({ findings: [finding] }), false)).toBe(false);
    expect(ready(check({ findings: [finding] }), true)).toBe(true);
    expect(ready(check(), false)).toBe(true);
  });
  it("send needs at least one tick", () => {
    expect(canSend([])).toBe(false);
    expect(canSend([{ check: check(), ticked: false, ack: false }])).toBe(false);
  });
  it("send waits for every ticked profile", () => {
    const a = { check: check(), ticked: true, ack: false };
    const b = { check: check({ id: "b", findings: [finding] }), ticked: true, ack: false };
    expect(canSend([a, b])).toBe(false);
    expect(canSend([a, { ...b, ack: true }])).toBe(true);
    expect(canSend([a, { ...b, ticked: false }])).toBe(true);
  });
});

describe("the route", () => {
  it("is the browser without gh", () => expect(route(needs({ gh: false, login: null }))).toBe("browser"));
  it("is the browser without a login", () => expect(route(needs({ login: null }))).toBe("browser"));
  it("is the browser without jq", () => expect(route(needs({ jq: false }))).toBe("browser"));
  it("is gh with all three", () => expect(route(needs())).toBe("gh"));
  it("the browser takes the first ticked profile", () => {
    expect(browserPick(["b", "a"])).toBe("b");
    expect(browserPick([])).toBeNull();
  });
});

describe("what the page tells the player", () => {
  it("names each missing thing", () => {
    const n = needsNotes(needs({ gh: false, login: null, jq: false }));
    expect(n.missing).toHaveLength(2);
    expect(n.missing.join(" ")).toMatch(/GitHub CLI/);
    expect(n.missing.join(" ")).toMatch(/jq/);
    expect(needsNotes(needs({ login: null })).missing.join(" ")).toMatch(/gh auth login/);
  });
  it("ticks what is found and says where it goes", () => {
    const n = needsNotes(needs());
    expect(n.missing).toEqual([]);
    expect(n.ok.join(" ")).toMatch(/sam/);
    expect(n.ok.join(" ")).toMatch(/a\/b/);
  });
  it("the summary counts sent and failed", () => {
    expect(summary([{ id: "a", url: "u" }, { id: "b", error: "x" }, { id: "c", url: "v" }])).toEqual({ sent: 2, failed: 1 });
  });
});

describe("moving between steps", () => {
  const item = (over = {}) => ({ check: check(), ticked: true, ack: false, ...over });
  it("choose to check needs a tick", () => {
    expect(canAdvance(0, [item({ ticked: false })])).toBe(false);
    expect(canAdvance(0, [item()])).toBe(true);
  });
  it("check to send needs every ticked profile ready", () => {
    const bad = item({ check: check({ findings: [finding] }) });
    expect(canAdvance(1, [item(), bad])).toBe(false);
    expect(canAdvance(1, [item(), { ...bad, ack: true }])).toBe(true);
  });
  it("cancel is not offered once sending starts", () => {
    expect([0, 1, 2, 3].map(canCancel)).toEqual([true, true, false, false]);
  });
});

describe("the editor's Submit button", () => {
  it("the footer button is on when a profile has changed", () => {
    expect(canSubmit([])).toBe(false);
    expect(canSubmit(["a"])).toBe(true);
  });
});
