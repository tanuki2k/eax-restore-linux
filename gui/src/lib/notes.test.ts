import { describe, expect, it } from "vitest";
import { parseNotes, pickNotes } from "./notes";

const gh = "https://github.com/tanuki2k/eax-restore-linux";

describe("parseNotes", () => {
  it("makes a list of the bullet lines, with bold inside", () => {
    const blocks = parseNotes("- New: a\n- Fixed: **b**");
    expect(blocks).toEqual([
      {
        kind: "ul",
        items: [
          [{ kind: "text", text: "New: a" }],
          [{ kind: "text", text: "Fixed: " }, { kind: "bold", text: "b" }],
        ],
      },
    ]);
  });
  it("splits paragraphs on a blank line and joins the lines of one", () => {
    const blocks = parseNotes("one\ntwo\n\nthree");
    expect(blocks).toEqual([
      { kind: "p", inlines: [{ kind: "text", text: "one two" }] },
      { kind: "p", inlines: [{ kind: "text", text: "three" }] },
    ]);
  });
  it("links only GitHub's own addresses", () => {
    const [ok] = parseNotes(`[docs](${gh})`);
    expect(ok).toEqual({ kind: "p", inlines: [{ kind: "link", text: "docs", href: gh }] });
    for (const bad of ["javascript:alert(1)", "https://example.com"]) {
      const [p] = parseNotes(`[x](${bad})`);
      expect(p.kind === "p" && p.inlines.every((i) => i.kind === "text")).toBe(true);
      expect(JSON.stringify(p)).toContain("x");
    }
  });
  it("leaves HTML as literal text", () => {
    expect(parseNotes("<script>alert(1)</script>")).toEqual([
      { kind: "p", inlines: [{ kind: "text", text: "<script>alert(1)</script>" }] },
    ]);
  });
  it("gives nothing for a blank file", () => {
    expect(parseNotes("  \n")).toEqual([]);
  });
});

describe("pickNotes", () => {
  const files = { "../../../.github/release-notes/gui-v1.0.0.md": "- hi" };
  it("finds the file for this version", () => {
    expect(pickNotes(files, "1.0.0")).toBe("- hi");
  });
  it("finds nothing for another version, no version, or a blank file", () => {
    expect(pickNotes(files, "1.0.1")).toBeNull();
    expect(pickNotes(files, null)).toBeNull();
    expect(pickNotes({ "x/gui-v1.0.0.md": "  \n" }, "1.0.0")).toBeNull();
  });
});
