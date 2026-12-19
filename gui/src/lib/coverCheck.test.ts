import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { checkCovers, resetCoverChecks } from "./coverCheck";

beforeEach(resetCoverChecks);
afterEach(() => vi.useRealTimers());

describe("checkCovers", () => {
  it("reloads only when covers were saved, and looks once per scope", async () => {
    const reload = vi.fn();
    await checkCovers("library", async () => 2, reload);
    await checkCovers("library", async () => 5, reload);
    expect(reload).toHaveBeenCalledTimes(1);
    const fetch = vi.fn(async () => 0);
    await checkCovers("editor", fetch, reload);
    expect(fetch).toHaveBeenCalledTimes(1);
    expect(reload).toHaveBeenCalledTimes(1);
  });
  it("swallows a failed download", async () => {
    await expect(checkCovers("editor", async () => Promise.reject("no network"), vi.fn())).resolves.toBeUndefined();
  });
  it("reloads while the download is still going, so covers appear as they arrive", async () => {
    vi.useFakeTimers();
    const reload = vi.fn();
    let finish!: (n: number) => void;
    const done = checkCovers("library", () => new Promise<number>((r) => (finish = r)), reload, 1000);
    await vi.advanceTimersByTimeAsync(3500);
    expect(reload).toHaveBeenCalledTimes(3);
    finish(4);
    await done;
    expect(reload).toHaveBeenCalledTimes(4);
    await vi.advanceTimersByTimeAsync(5000);
    expect(reload).toHaveBeenCalledTimes(4);
  });
});

describe("cover status", () => {
  it("is loading during the lookup, then done, and idle when it fails", async () => {
    const { coverStatus } = await import("./coverStatus.svelte");
    let finish!: (n: number) => void;
    const run = checkCovers("library", () => new Promise<number>((r) => (finish = r)), vi.fn());
    expect(coverStatus.library).toBe("loading");
    finish(0);
    await run;
    expect(coverStatus.library).toBe("done");
    await checkCovers("editor", async () => Promise.reject("offline"), vi.fn());
    expect(coverStatus.editor).toBe("idle");
  });
});

describe("forgetCoverCheck", () => {
  it("lets a refresh look for covers again", async () => {
    const { forgetCoverCheck } = await import("./coverCheck");
    const fetch = vi.fn(async () => 0);
    await checkCovers("editor", fetch, vi.fn());
    await checkCovers("editor", fetch, vi.fn());
    expect(fetch).toHaveBeenCalledTimes(1);
    forgetCoverCheck("editor");
    await checkCovers("editor", fetch, vi.fn());
    expect(fetch).toHaveBeenCalledTimes(2);
  });
});
