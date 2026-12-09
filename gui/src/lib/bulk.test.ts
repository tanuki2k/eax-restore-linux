import { describe, expect, it } from "vitest";
import { eaxUnifiedTable, musicText, soundLogTable, vcrunTable } from "./strings";
import { TOOLS } from "./tools";

describe("the Tools tables", () => {
  it("counts the games on each button", () => {
    expect(musicText.add(0)).toBe("Add DirectMusic");
    expect(musicText.add(2)).toBe("Add DirectMusic to 2 games");
    expect(vcrunTable.add(1)).toBe("Install VC++ runtime in 1 game");
    expect(eaxUnifiedTable.add(3)).toBe("Install EAX Unified in 3 games");
    expect(soundLogTable.add(0)).toBe("Turn on the log");
    expect(soundLogTable.remove(2)).toBe("Turn off the log in 2 games");
  });

  it("lets only the sound log be undone from its table", () => {
    expect("remove" in vcrunTable).toBe(false);
    expect("remove" in eaxUnifiedTable).toBe(false);
  });

  it("gives every tool but the two that need a game's own page a table", () => {
    const withTable = TOOLS.filter((t) => t.table).map((t) => t.id);
    expect(withTable).toEqual(["sound-log", "vcrun", "eax-unified", "direct-music"]);
  });
});
