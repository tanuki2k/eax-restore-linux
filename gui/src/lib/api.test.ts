import { describe, expect, it } from "vitest";
import { ratingLabel, statusLabel } from "./api";

describe("labels", () => {
  it("names every status the way the library shows it", () => {
    expect(statusLabel("enabled")).toBe("Enabled");
    expect(statusLabel("ready")).toBe("Ready to install");
    expect(statusLabel("not_on_pc")).toBe("Not on this PC");
    expect(statusLabel("cant_install")).toBe("Can't install");
  });

  it("names every rating", () => {
    expect(ratingLabel("verified")).toBe("Verified");
    expect(ratingLabel("playable")).toBe("Playable");
    expect(ratingLabel("unsupported")).toBe("Unsupported");
    expect(ratingLabel("unknown")).toBe("Unknown");
  });
});
