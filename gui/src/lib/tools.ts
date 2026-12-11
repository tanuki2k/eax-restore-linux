import type { GameCard } from "./api";
import { storeLabel } from "./format";
import { tools as t } from "./strings";

export interface Tool {
  id: string;
  title: string;
  blurb: string;
  /** The row on the setup page this tool is about. */
  row: string;
  /** Lists the games with a table of its own, instead of asking for one. */
  table?: "vcrun" | "eax_unified" | "sound_log" | "direct_music" | "update_builds";
}

/** The setup page's own row names, and the two groups that aren't rows. */
export const KNOWN_ROWS = [
  "game_settings",
  "speakers",
  "sound_log",
  "vcrun",
  "eax_unified",
  "direct_music",
  "update_builds",
];

export const TOOLS: Tool[] = [
  { id: "game-settings", row: "game_settings", ...t.gameSettings },
  { id: "speakers", row: "speakers", ...t.speakers },
  { id: "sound-log", row: "sound_log", table: "sound_log", ...t.soundLog },
  { id: "vcrun", row: "vcrun", table: "vcrun", ...t.vcrun },
  { id: "eax-unified", row: "eax_unified", table: "eax_unified", ...t.eaxUnified },
  { id: "direct-music", row: "direct_music", table: "direct_music", ...t.directMusic },
  { id: "update-builds", row: "update_builds", table: "update_builds", ...t.updateBuilds },
];

export interface InstalledGame {
  card: GameCard;
  /** The name, with the store or launcher added when the same game is listed twice. */
  label: string;
}

/** The games that have the fix, by name, for a tool to pick from. */
export const installedGames = (games: GameCard[]): InstalledGame[] =>
  labelled(games.filter((g) => g.status === "enabled"));

/** Every game found on this PC: each has a prefix that might need deleting. */
export const gamesOnThisPc = (games: GameCard[]): InstalledGame[] =>
  labelled(games.filter((g) => g.status !== "not_on_pc"));

function labelled(have: GameCard[]): InstalledGame[] {
  const count = new Map<string, number>();
  for (const g of have) count.set(g.name, (count.get(g.name) ?? 0) + 1);
  return have
    .map((card) => {
      const where = card.via ?? (card.store ? storeLabel(card.store) : null);
      const twice = (count.get(card.name) ?? 0) > 1 && where;
      return { card, label: twice ? `${card.name} (${where})` : card.name };
    })
    .sort((a, b) => a.card.name.localeCompare(b.card.name));
}
