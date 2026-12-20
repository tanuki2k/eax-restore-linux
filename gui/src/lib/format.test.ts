import { describe, expect, it } from "vitest";
import { apiLabel, eaxVersionsLabel, formatBytes, formatReleased, storeLabel } from "./format";

describe("formatReleased", () => {
  it("says a full date the way a person would", () => {
    expect(formatReleased("2000-06-23")).toBe("23 June 2000");
  });
  it("keeps a year on its own", () => expect(formatReleased("2000")).toBe("2000"));
  it("passes through what it can't read", () => expect(formatReleased("mid 2000")).toBe("mid 2000"));
  it("is empty for empty", () => expect(formatReleased("")).toBe(""));
});

describe("labels", () => {
  it("names the stores", () => {
    expect(storeLabel("steam")).toBe("Steam");
    expect(storeLabel("gog")).toBe("GOG");
    expect(storeLabel("epic")).toBe("epic");
  });
  it("names the audio APIs", () => {
    expect(apiLabel("directsound3d")).toBe("DirectSound3D");
    expect(apiLabel("openal")).toBe("OpenAL");
    expect(apiLabel("other")).toBe("other");
  });
});


describe("formatBytes", () => {
  it("picks the unit a person would", () => {
    expect(formatBytes(0)).toBe("0 bytes");
    expect(formatBytes(1)).toBe("1 byte");
    expect(formatBytes(12_400)).toBe("12 KB");
    expect(formatBytes(3_400_000)).toBe("3.4 MB");
    expect(formatBytes(48_000_000)).toBe("48 MB");
    expect(formatBytes(2_100_000_000)).toBe("2.1 GB");
  });
});

describe("eaxVersionsLabel", () => {
  it("drops the .0 and lists the versions in order", () => {
    expect(eaxVersionsLabel(["1.0", "2.0", "3.0"])).toBe("EAX 1, 2, 3");
    expect(eaxVersionsLabel(["4.0", "5.0"])).toBe("EAX 4, 5");
  });
  it("keeps a version that isn't a whole number", () => {
    expect(eaxVersionsLabel(["2.5"])).toBe("EAX 2.5");
  });
  it("is empty when the game lists none, so the card can say so", () => {
    expect(eaxVersionsLabel([])).toBe("");
  });
});
