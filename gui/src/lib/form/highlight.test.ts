import { describe, expect, it } from "vitest";
import { tokens } from "./highlight";

const kinds = (text: string) => tokens(text).filter((t) => t.kind !== "plain").map((t) => `${t.kind} ${t.text}`);

describe("tokens", () => {
  it("never loses or changes a character", () => {
    for (const text of ['{"a": 1}', '{"a": "<b>&", "open', "", '"\\"q\\"": nope', "{\n\t\"x\": -1.5e3\n}\n"]) {
      expect(tokens(text).map((t) => t.text).join("")).toBe(text);
    }
  });

  it("tells keys, strings, numbers and words apart", () => {
    expect(kinds('{"a": "b", "n": 12, "t": true, "z": null}')).toEqual([
      'key "a"', 'string "b"', 'key "n"', "number 12", 'key "t"', "word true", 'key "z"', "word null",
    ]);
  });
});
