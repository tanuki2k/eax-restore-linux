import type { GameCard, MusicGame } from "./api";

export interface MusicRow {
  game: MusicGame;
  card: GameCard;
}

export const musicRows = (games: MusicGame[], cards: GameCard[]): MusicRow[] =>
  games
    .flatMap((game) => {
      const card = cards.find((c) => c.key === game.key);
      return card ? [{ game, card }] : [];
    })
    .sort((a, b) => a.card.name.localeCompare(b.card.name));

/** The games DirectMusic can go into: not there yet, and with a prefix to put it in. */
export const needing = (rows: MusicRow[]): Set<string> =>
  new Set(rows.filter((r) => r.game.state === "missing").map((r) => r.game.key));
