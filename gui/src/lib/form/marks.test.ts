import { describe, expect, it } from "vitest";
import { revertTweak, tweakUnsaved, unsavedFields } from "./marks";
import { sectionOf } from "./paths";

const base = () => ({
  name: "Deus Ex",
  eax: { api: "directsound3d" },
  stores: { steam: { id: 1 } as Record<string, unknown> } as Record<string, Record<string, unknown>>,
  install: { tweaks: ["eax_unified"] },
  game_config: {
    files: { "a.ini": { format: "ini", locations: ["game_exe:a.ini"] } },
    audio_settings: [{ title: "Enable EAX", reason: "r", changes: { "a.ini": { k: "1" } } }],
  },
});

describe("unsaved marks", () => {
  it("finds nothing in an untouched game, or in a box typed in and cleared", () => {
    expect(unsavedFields(base(), base())).toEqual([]);
    expect(unsavedFields({ ...base(), notes: "" }, base())).toEqual([]);
  });

  it("marks one tick by membership, on its own tab", () => {
    const game = base();
    game.install.tweaks.push("expand_audio_limits");
    expect(tweakUnsaved(game, base(), "expand_audio_limits")).toBe(true);
    expect(tweakUnsaved(game, base(), "eax_unified")).toBe(false);
    const found = unsavedFields(game, base());
    expect(found).toEqual([["install", "tweaks", "expand_audio_limits"]]);
    expect(sectionOf(found[0])).toBe("openal");
    revertTweak(game, base(), "expand_audio_limits");
    expect(game.install.tweaks).toEqual(["eax_unified"]);
  });

  it("names the field that changed", () => {
    const game = base();
    game.game_config.audio_settings[0].title = "Enable EAX!";
    game.game_config.files["a.ini"].format = "key_value";
    game.stores.gog = { id: 2 };
    expect(unsavedFields(game, base())).toEqual([
      ["stores", "gog"],
      ["game_config", "files", "a.ini", "format"],
      ["game_config", "audio_settings", 0, "title"],
    ]);
  });

  it("marks the list when a setting was deleted", () => {
    const game = base();
    game.game_config.audio_settings = [];
    expect(unsavedFields(game, base())).toEqual([["game_config", "audio_settings"]]);
  });
});
