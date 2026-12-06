import { describe, expect, it } from "vitest";
import { fieldKind, noneLabel, resolveRef } from "./schema";

const root = {
  $defs: {
    api: { type: "string", enum: ["directsound3d", "openal"] },
    store: { type: "object", properties: { id: { type: "integer" } } },
    versions: { type: "array", items: { type: "string", enum: ["1.0", "2.0"] } },
  },
};

describe("resolveRef", () => {
  it("follows a reference, and a chain of them", () => {
    expect(resolveRef(root, { $ref: "#/$defs/api" }).enum).toEqual(["directsound3d", "openal"]);
    const chained = { $defs: { a: { $ref: "#/$defs/b" }, b: { type: "boolean" } } };
    expect(resolveRef(chained, { $ref: "#/$defs/a" }).type).toBe("boolean");
  });

  it("gives an empty schema for nothing or a dead reference", () => {
    expect(resolveRef(root, undefined)).toEqual({});
    expect(resolveRef(root, { $ref: "#/$defs/missing" })).toEqual({});
  });
});

describe("fieldKind", () => {
  it("picks a control by the schema's type", () => {
    expect(fieldKind(root, { $ref: "#/$defs/api" }, "api")).toBe("enum");
    expect(fieldKind(root, { type: "boolean" }, "built_in")).toBe("boolean");
    expect(fieldKind(root, { type: "integer" }, "id")).toBe("integer");
    expect(fieldKind(root, { type: "string" }, "name")).toBe("text");
    expect(fieldKind(root, { $ref: "#/$defs/store" }, "steam")).toBe("group");
  });

  it("gives paragraphs a text area", () => {
    for (const k of ["description", "notes", "reason", "problem", "fix", "store_details", "patches", "follow_up"]) {
      expect(fieldKind(root, { type: "string" }, k)).toBe("long");
    }
    expect(fieldKind(root, { type: "string" }, "title")).toBe("text");
  });

  it("tells arrays apart by what they hold", () => {
    expect(fieldKind(root, { $ref: "#/$defs/versions" }, "versions")).toBe("chips");
    expect(fieldKind(root, { type: "array", items: { type: "object", properties: {} } }, "audio_settings")).toBe("cards");
    expect(fieldKind(root, { type: "array", items: { type: "string" } }, "rollback_steps")).toBe("list");
  });

  it("never throws on something it doesn't know", () => {
    expect(fieldKind(root, { type: "object", additionalProperties: {} }, "files")).toBe("unsupported");
    expect(fieldKind(root, {}, "x")).toBe("unsupported");
  });
});

describe("noneLabel", () => {
  it("says what leaving a choice empty means", () => {
    expect(noneLabel(["compatibility"], {})).toBe("Unknown (not checked yet)");
    expect(noneLabel(["stores", "steam", "compatibility"], {})).toBe("Same as Overview");
    expect(noneLabel(["eax", "api"], { default: "openal" })).toBe("Default (openal)");
    expect(noneLabel(["eax", "api"], {})).toBe("Not set");
  });
});
