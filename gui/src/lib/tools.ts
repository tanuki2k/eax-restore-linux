import type { GameCard } from "./api";
import { storeLabel } from "./format";
import { tools as t } from "./strings";

export interface Tool {
  id: string;
  title: string;
  blurb: string;
  /** The table this tool opens, which lists the games it applies to. */
  table: "vcrun" | "eax_unified" | "sound_log" | "direct_music" | "update_builds";
}

export const TOOLS: Tool[] = [
  { id: "sound-log", table: "sound_log", ...t.soundLog },
  { id: "vcrun", table: "vcrun", ...t.vcrun },
  { id: "eax-unified", table: "eax_unified", ...t.eaxUnified },
  { id: "direct-music", table: "direct_music", ...t.directMusic },
  { id: "update-builds", table: "update_builds", ...t.updateBuilds },
];

export interface InstalledGame {
  card: GameCard;
  /** The name, with the store or launcher added when the same game is listed twice. */
  label: string;
}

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
