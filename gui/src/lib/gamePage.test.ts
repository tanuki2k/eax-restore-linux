import { describe, expect, it } from "vitest";
import type { GameDetail, GameStatus } from "./api";
import { checksLink, eaxNote, facts, railRows, statusBox, tabOfRow } from "./gamePage";

const game = (over: Partial<GameDetail> = {}) =>
  ({ name: "Test Game", problem: "", fix: "", rollback: false, ...over }) as GameDetail;
const status = (over: Partial<GameStatus> = {}): GameStatus => ({
  gate: null,
  gate_lines: [],
  problem: null,
  blocked: false,
  checks: [],
  warnings: [],
  failures: [],
  enabled: false,
  installed: [],
  update: null,
  folder: "~/g",
  prefix: "~/p",
  ...over,
});
const card = { name: "Test Game", rating: "verified", status: "ready" } as const;

describe("statusBox", () => {
  it("offers Install when nothing is in the way", () => {
    const b = statusBox(card, game(), status(), null);
    expect([b.tone, b.action, b.disabled]).toEqual(["ready", "install", false]);
  });

  it("disables Install behind a gate, with the follow-on lines as steps", () => {
    const s = status({ gate: "not_rolled_back", gate_lines: ["No EAX.", "Pick the branch.", "Then check again."], blocked: true });
    const b = statusBox(card, game({ problem: "Removed." }), s, null);
    expect(b.disabled).toBe(true);
    expect(b.title).toBe("Roll Test Game back before installing");
    expect(b.steps).toEqual(["Pick the branch.", "Then check again."]);
    expect(b.saysProblem).toBe(true);
  });

  it("disables Install when a check fails", () => {
    const s = status({ blocked: true, failures: [{ kind: "no_exe", exe: "game.exe" }] });
    const b = statusBox(card, game(), s, null);
    expect([b.disabled, b.text]).toEqual([true, ["game.exe wasn't found in the game's folder."]]);
  });

  it("names protontricks for a Steam game that's missing it", () => {
    const b = statusBox(card, game(), status({ blocked: true, failures: [{ kind: "no_protontricks" }] }), null);
    expect(b.text[0]).toContain("protontricks isn't installed");
  });

  it("lets a warning through and says what it costs", () => {
    const s = status({ warnings: [{ kind: "config", file: "a.ini", settings: ["Enable EAX"] }] });
    const b = statusBox(card, game(), s, null);
    expect([b.tone, b.disabled, b.title]).toEqual(["warn", false, "You can install, but one setting will be skipped"]);
    expect(b.text).toEqual([
      "Test Game hasn't created a.ini yet, so “Enable EAX” will be skipped.",
      "Launch the game at least once, close it, then check again.",
    ]);
  });

  it("doesn't claim only settings are at stake when something else is wrong too", () => {
    const s = status({ warnings: [{ kind: "ntfs" }, { kind: "config", file: "a.ini", settings: ["Enable EAX"] }] });
    expect(statusBox(card, game(), s, null).title).toBe("You can install, but check this first");
  });

  it("shows a playable game's catch and its extra steps", () => {
    const b = statusBox({ ...card, rating: "playable" }, game({ problem: "No music.", fix: "Type snd_restart." }), status(), null);
    expect([b.tone, b.text, b.extra]).toEqual(["catch", ["No music."], "Type snd_restart."]);
  });

  it("has no Install for an unsupported game", () => {
    const b = statusBox({ ...card, rating: "unsupported", status: "cant_install" }, game({ problem: "No EAX." }), status(), null);
    expect([b.action, b.title]).toEqual(["none", "No EAX to restore"]);
  });

  it("believes the fresh check over the card the page was opened with", () => {
    const b = statusBox(card, game(), status({ installed: ["DSOAL r693", "OpenAL Soft 1.25.2"] }), null);
    expect([b.action, b.text]).toEqual(["installed", ["DSOAL r693 and OpenAL Soft 1.25.2 are installed."]]);
    const after = statusBox({ ...card, status: "enabled" }, game(), status(), null);
    expect(after.action).toBe("install");
  });

  it("keeps Uninstall for an expansion the base game's install covers", () => {
    const b = statusBox({ ...card, status: "enabled" }, game(), status({ enabled: true }), null);
    expect([b.action, b.text]).toEqual(["installed", []]);
  });

  it("doesn't check a game that isn't on this PC", () => {
    const b = statusBox({ ...card, status: "not_on_pc" }, game(), null, null);
    expect([b.title, b.action, b.recheck]).toEqual(["Not on this PC", "none", false]);
  });
});

describe("eaxNote", () => {
  const g = (over = {}) => ({ rollback: false, built_in: false, ...over });
  it("is empty for a plain build", () => {
    expect(eaxNote("verified", g())).toBe("");
  });
  it("checks unsupported first, then a rollback, then built in", () => {
    expect(eaxNote("unsupported", g({ rollback: true, built_in: true }))).toBe("not in this build");
    expect(eaxNote("verified", g({ rollback: true, built_in: true }))).toBe("restorable");
    expect(eaxNote("verified", g({ built_in: true }))).toBe("already built in");
  });
});

describe("facts", () => {
  const full = game({
    released: "2002-06-18",
    store: "gog",
    store_id: "1207658890",
    eax_versions: ["1.0", "2.0"],
    eax_api: "directsound3d",
    sound_system: "miles",
    restore_with: "DSOAL + OpenAL Soft",
  });
  it("follows the script's order, with the rating first", () => {
    expect(facts({ rating: "verified" }, full).map((f) => f.id)).toEqual(["compat", "released", "id", "eax", "audio", "restore"]);
  });
  it("puts the sound system after the API and leaves out what the entry lacks", () => {
    const list = facts({ rating: "unknown" }, game({ eax_versions: [], eax_api: "openal" }));
    expect(list.map((f) => f.id)).toEqual(["compat", "eax", "audio"]);
    expect(list[0]).toMatchObject({ value: "Unknown", tone: "unknown" });
    expect(list[1].value).toBe("None");
    expect(facts({ rating: "verified" }, full).find((f) => f.id === "audio")?.value).toContain("(Miles)");
  });
  it("carries the EAX note beside the versions", () => {
    const list = facts({ rating: "verified" }, game({ ...full, rollback: true }));
    expect(list.find((f) => f.id === "eax")?.note).toBe("restorable");
  });
});

describe("checksLink", () => {
  const c = (level: "ok" | "warn" | "fail" | "unknown") => ({ level, label: "x", value: "" });
  it("counts what passed", () => {
    expect(checksLink([c("ok"), c("ok")])).toMatchObject({ text: "2 checks passed", review: 0, passed: 2 });
  });
  it("says how many need a look", () => {
    expect(checksLink([c("ok"), c("warn"), c("fail")]).text).toBe("2 to review, 1 check passed");
  });
});

describe("railRows", () => {
  const row = (kind: string, chosen: number, original: number) => ({
    kind, title: kind, chosen, original, detected: false,
    options: [{ label: "A", help: "" }, { label: "B", help: "" }],
  });
  const setting = (category: "audio" | "optional", ticked: boolean) =>
    ({ title: "t", category, reason: "", follow_up: "", ticked, tickable: true, status: "offer" }) as const;
  it("lists each choice, then the setting counts", () => {
    const rows = railRows({ sections: [{ title: "s", rows: [row("speakers", 1, 0)] }], settings: [setting("audio", true), setting("audio", false), setting("optional", false)] });
    expect(rows.map((r) => [r.tab, r.value, r.changed])).toEqual([
      ["restore", "B", true],
      ["audio", "1 on", false],
      ["optional", "0 on", false],
    ]);
  });
  it("skips a count when the game has no settings in that group", () => {
    expect(railRows({ sections: [], settings: [setting("optional", true)] }).map((r) => r.tab)).toEqual(["optional"]);
  });
});

describe("tabOfRow", () => {
  it("sends the game settings row to its tab and the rest to Restore EAX", () => {
    expect([tabOfRow("game_settings"), tabOfRow("speakers"), tabOfRow("sound_log")]).toEqual(["audio", "restore", "restore"]);
  });
});
