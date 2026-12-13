import type { GameCard } from "./api";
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
}

/** Every game found on this PC: each has a prefix that might need deleting. A game two launchers run is listed once for each. */
export const gamesOnThisPc = (games: GameCard[]): InstalledGame[] =>
  games
    .filter((g) => g.status !== "not_on_pc")
    .map((card) => ({ card }))
    .sort((a, b) => a.card.name.localeCompare(b.card.name) || (a.card.via ?? "").localeCompare(b.card.via ?? ""));
