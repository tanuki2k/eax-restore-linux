import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { DEFAULT_THEME, THEMES, type Theme } from "./themes";

// The stylesheets as text, so the test can compare them with themes.ts.
const read = (f: string) => readFileSync(new URL(f, import.meta.url), "utf8");
const css = read("./themes.css");
const tokens = read("./tokens.css");

const KEYS = ["bg", "sidebar", "panel", "panel2", "line", "text", "mute", "brass", "teal", "blue", "red", "warn", "onAccent"] as const;
const VAR: Record<(typeof KEYS)[number], string> = {
  bg: "--bg", sidebar: "--sidebar", panel: "--panel", panel2: "--panel2", line: "--line", text: "--text",
  mute: "--mute", brass: "--brass", teal: "--teal", blue: "--blue", red: "--red", warn: "--warn", onAccent: "--on-accent",
};

function luminance(hex: string): number {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((c) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}
const contrast = (a: string, b: string) => {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
};

describe("themes", () => {
  it("have unique ids and a value for every colour", () => {
    expect(new Set(THEMES.map((t) => t.id)).size).toBe(THEMES.length);
    for (const t of THEMES) for (const k of KEYS) expect(t[k], `${t.id}.${k}`).toMatch(/^#[0-9a-f]{6}$/);
  });

  it("keep the default look exactly as tokens.css sets it", () => {
    for (const k of KEYS) expect(tokens, k).toContain(`${VAR[k]}: ${DEFAULT_THEME[k]};`);
  });

  it("have a block in themes.css with the same values", () => {
    for (const t of THEMES.filter((t) => t.id !== DEFAULT_THEME.id)) {
      const block = css.slice(css.indexOf(`[data-theme="${t.id}"]`));
      const body = block.slice(0, block.indexOf("}"));
      expect(body, t.id).toContain(`color-scheme: ${t.scheme};`);
      for (const k of KEYS) expect(body, `${t.id}.${k}`).toContain(`${VAR[k]}: ${t[k]};`);
    }
  });

  it.each(THEMES.map((t) => [t.id, t] as [string, Theme]))("%s is readable", (_id, t) => {
    expect(contrast(t.text, t.bg), "text on background").toBeGreaterThanOrEqual(4.5);
    expect(contrast(t.text, t.panel), "text on panel").toBeGreaterThanOrEqual(4.5);
    expect(contrast(t.onAccent, t.brass), "text on accent").toBeGreaterThanOrEqual(4.5);
    expect(contrast(t.mute, t.bg), "muted text on background").toBeGreaterThanOrEqual(3.5);
    expect(contrast(t.mute, t.panel), "muted text on panel").toBeGreaterThanOrEqual(3.5);
  });
});
