import { describe, expect, it } from "vitest";
import type { GameDetail, GameStatus } from "./api";
import { statusBox } from "./gamePage";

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
