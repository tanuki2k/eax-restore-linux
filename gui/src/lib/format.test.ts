import { describe, expect, it } from "vitest";
import { apiLabel, formatReleased, storeLabel } from "./format";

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
