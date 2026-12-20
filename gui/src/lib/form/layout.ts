// Which tab holds each field of a game, and the rules for what a tab offers.
// layout.test.ts walks data/schema.json, so a new field can't be left without a place.
/* eslint-disable @typescript-eslint/no-explicit-any */

import type { Section } from "./paths";

export const SECTIONS: Section[] = ["general", "eax", "stores", "patches", "compat", "openal", "game"];

const STORE_FIELDS = [
  "id", "delisted", "store_details",
  "api", "compatibility", "problem",
  "beta_branch", "rollback_version", "rollback_steps", "rollback_steps_by_launcher", "rollback_builds",
  "extra_exe_folders", "companion_apps", "id_source", "official_patches",
];

export const ALSOFT: { group: "reverb" | "general"; key: string }[] = [
  { group: "reverb", key: "boost" },
  { group: "general", key: "sources" },
  { group: "general", key: "frequency" },
  { group: "general", key: "default-reverb" },
  { group: "general", key: "resampler" },
];

export const PLACED: Record<Section, string[]> = {
  general: ["name", "description", "released", "exe", "notes", "sources"],
  eax: ["compatibility", "eax.problem", "eax.fix", "eax.api", "eax.versions", "eax.built_in", "eax.sound_system"],
  // The Non-store copy tab holds the files that find a copy no store sold.
  stores: [...STORE_FIELDS.map((k) => `stores.${k}`), "marker_files"],
  // The game's own list, and the store lists that replace it for one store.
  patches: ["patches", "stores.patches"],
  // One array in the file, ticked on two tabs: `install.tweaks` is listed once, under the first.
  compat: ["install.tweaks"],
  openal: [...ALSOFT.map((a) => `install.alsoft_ini.${a.group}.${a.key}`), "install.alsoft_verified"],
  game: [
    "files.format", "files.locations", "files.all_locations", "files.if_missing", "files.crash_marker",
    "setting.title", "setting.reason", "setting.follow_up", "setting.verified", "setting.changes",
    "setting.only_if.speakers", "setting.only_if.stores",
  ],
};

export type Store = "steam" | "gog" | "non_store";

/** The Stores tab's switch. */
export type StoreTab = Store;

const ONLY: Record<string, Store> = { beta_branch: "steam", companion_apps: "steam", rollback_builds: "gog", rollback_version: "gog", rollback_steps_by_launcher: "gog", official_patches: "non_store" };
/** What a copy with no store has no use for: an ID, a delisting, and anything about rolling back. */
const STORE_ONLY = ["id", "delisted", "id_source", "rollback_steps", "rollback_steps_by_launcher", "rollback_version", "beta_branch", "rollback_builds", "companion_apps"];

/** The launchers whose rollback steps can differ, as the database keys them. */
export const LAUNCHERS = ["heroic", "irori", "faugus", "lutris", "bottles"] as const;

export const storeFields = (store: Store): string[] =>
  STORE_FIELDS.filter((f) => (!ONLY[f] || ONLY[f] === store) && !(store === "non_store" && STORE_ONLY.includes(f)));

export const TWEAKS = {
  dependencies: ["eax_unified", "directmusic"],
  workarounds: ["com_registry_routing", "limit_cpu_threads"],
  limits: ["expand_audio_limits"],
} as const;

/** These two only mean something for a DirectSound3D game. */
export const DS_ONLY: readonly string[] = ["eax_unified", "com_registry_routing"];

/** False only when the game, and every store that says otherwise, is OpenAL. An unset API doesn't rule it out. */
export function usesDirectSound(game: any): boolean {
  return game.eax?.api !== "openal" || Object.values(game.stores ?? {}).some((s: any) => s?.api === "directsound3d");
}

export const ratingOf = (game: any, store: Store): string => game.stores?.[store]?.compatibility ?? game.compatibility ?? "";

/** A store ID finds the game, so nothing else has to. */
export const hasStoreId = (game: any): boolean => Object.values(game.stores ?? {}).some((s: any) => !!s?.id);

export function tabCount(game: any, section: Section): number {
  const ticks: string[] = game.install?.tweaks ?? [];
  const limits = ticks.filter((t) => (TWEAKS.limits as readonly string[]).includes(t)).length;
  switch (section) {
    case "stores":
      return Object.keys(game.stores ?? {}).length;
    case "patches":
      return (game.patches?.length ?? 0) + Object.values(game.stores ?? {}).filter((s: any) => s?.patches?.length).length;
    case "compat":
      return ticks.length - limits;
    case "openal":
      return limits + ALSOFT.filter((a) => game.install?.alsoft_ini?.[a.group]?.[a.key]).length;
    case "game":
      return (game.game_config?.audio_settings?.length ?? 0) + (game.game_config?.optional_settings?.length ?? 0);
    default:
      return 0;
  }
}

export const SPEAKERS = ["stereo", "headphones", "matrix", "surround", "quad", "surround51", "surround61", "surround71"] as const;

type OnlyIf = { stores?: string[]; speakers?: string | string[] };

export const speakersOf = (onlyIf: OnlyIf | undefined): string[] => [onlyIf?.speakers ?? []].flat();

/** One choice is written as text and several as a list, as the files already do, so an untouched file stays as it was. */
export function setSpeakers(setting: { only_if?: OnlyIf }, list: string[]): void {
  const order = SPEAKERS as readonly string[];
  const next = [...list].sort((a, b) => order.indexOf(a) - order.indexOf(b));
  if (next.length === 0) {
    delete setting.only_if?.speakers;
    if (setting.only_if && Object.keys(setting.only_if).length === 0) delete setting.only_if;
    return;
  }
  (setting.only_if ??= {}).speakers = next.length === 1 ? next[0] : next;
}
