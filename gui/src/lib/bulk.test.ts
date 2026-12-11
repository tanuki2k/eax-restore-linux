import { describe, expect, it } from "vitest";
import { eaxUnifiedTable, musicText, soundLogTable, vcrunTable } from "./strings";
import { TOOLS } from "./tools";

describe("the Tools tables", () => {
  it("counts the games on each button", () => {
    expect(musicText.add(0)).toBe("Add DirectMusic");
    expect(musicText.add(2)).toBe("Add DirectMusic to 2 games");
    expect(musicText.apply(1)).toBe("Add DirectMusic to 1 game");
    expect(musicText.changes(0)).toBe("Nothing to add");
    expect(musicText.changes(2)).toBe("2 games to add");
    expect(vcrunTable.apply(2)).toBe("Apply to 2 games");
    expect(vcrunTable.changes(2)).toBe("2 changes");
    expect(vcrunTable.add(1)).toBe("Install VC++ runtime in 1 game");
    expect(eaxUnifiedTable.add(3)).toBe("Install EAX Unified in 3 games");
    expect(soundLogTable.apply(0)).toBe("Apply");
    expect(soundLogTable.apply(2)).toBe("Apply to 2 games");
    expect(soundLogTable.changes(1)).toBe("1 change");
    expect(soundLogTable.will.level("Full")).toBe("Will change to Full");
    expect(soundLogTable.logs.done(1, "2 MB")).toBe("Deleted 1 log file, freeing 2 MB.");
    expect(soundLogTable.logs.done(3, "2 MB")).toBe("Deleted 3 log files, freeing 2 MB.");
    expect(soundLogTable.logs.deleteAll("4.0 MB")).toBe("Delete all log files (4.0 MB)");
    expect(soundLogTable.logs.dialog.title("BioShock")).toBe("Delete BioShock's log files?");
    expect(soundLogTable.logs.dialog.title("Thief Gold")).toBe("Delete Thief Gold's log files?");
    expect(soundLogTable.logs.dialog.found("BioShock", "4.2 MB")).toBe("BioShock's log files take up 4.2 MB.");
    expect(soundLogTable.logs.dialog.foundAll("9.1 MB")).toBe("The log files for all games take up 9.1 MB.");
    expect(soundLogTable.logs.dialog.keepAll(1)).toContain("log files of 1 game.");
    expect(soundLogTable.logs.dialog.keepAll(3)).toContain("log files of 3 games.");
  });

  it("gives every tool switches, and only EAX Unified and DirectMusic lock a game that has it on", () => {
    expect("apply" in vcrunTable).toBe(true);
    expect("keep" in vcrunTable).toBe(false);
    expect("keep" in soundLogTable).toBe(false);
    expect(vcrunTable.will.off).toBe("Will remove");
    expect(vcrunTable.switchAll).toBe("Switch on all that need it");
    expect("apply" in eaxUnifiedTable).toBe(true);
    expect(eaxUnifiedTable.keep).toBe(true);
    expect(eaxUnifiedTable.addOne).toBe("Install");
    expect(musicText.addOne).toBe("Add");
    expect(eaxUnifiedTable.apply(2)).toBe("Install EAX Unified in 2 games");
    expect(soundLogTable.cards[0].items.join(" ")).toContain("launcher");
    expect(soundLogTable.levels.basic).toBe("Basic");
  });

  it("gives every tool but the two that need a game's own page a table", () => {
    const withTable = TOOLS.filter((t) => t.table).map((t) => t.id);
    expect(withTable).toEqual(["sound-log", "vcrun", "eax-unified", "direct-music", "update-builds"]);
  });
});
