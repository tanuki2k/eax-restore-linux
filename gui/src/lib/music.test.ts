import { describe, expect, it } from "vitest";
import type { GameCard, MusicGame } from "./api";
import { musicRows, needing } from "./music";
import { musicText } from "./strings";

const card = (key: string) => ({ key, name: key }) as unknown as GameCard;
const game = (key: string, state: MusicGame["state"]) => ({ key, state, engine: "DSOAL", parts: 0, dsound: false }) as MusicGame;

describe("the DirectMusic table", () => {
  it("lists games by name, leaving out any the library doesn't have", () => {
    const rows = musicRows([game("b", "missing"), game("gone", "missing"), game("a", "installed")], [card("a"), card("b")]);
    expect(rows.map((r) => r.card.name)).toEqual(["a", "b"]);
  });

  it("selects only the games that can take it", () => {
    const rows = musicRows([game("a", "installed"), game("b", "missing"), game("c", "no_prefix")], [card("a"), card("b"), card("c")]);
    expect([...needing(rows)]).toEqual(["b"]);
  });

  it("counts the games on the button", () => {
    expect(musicText.add(0)).toBe("Add DirectMusic");
    expect(musicText.add(1)).toBe("Add DirectMusic to 1 game");
    expect(musicText.add(2)).toBe("Add DirectMusic to 2 games");
  });
});
