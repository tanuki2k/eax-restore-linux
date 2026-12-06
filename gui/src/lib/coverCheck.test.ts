import { beforeEach, describe, expect, it, vi } from "vitest";
import { checkCovers, resetCoverChecks } from "./coverCheck";

beforeEach(resetCoverChecks);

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
});
