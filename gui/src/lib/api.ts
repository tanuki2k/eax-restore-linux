import { invoke } from "@tauri-apps/api/core";
import { strings } from "./strings";

export type Rating = "verified" | "playable" | "unsupported" | "unknown";
export type StatusKind = "enabled" | "ready" | "not_on_pc" | "cant_install";

/** One game as the library draws it. The keys are the Rust struct's, as serialised. */
export interface GameCard {
  key: string;
  favourite_key: string | null;
  name: string;
  year: string;
  store: string | null;
  via: string | null;
  rating: Rating;
  status: StatusKind;
  favourite: boolean;
  art: string | null;
}

export interface Library {
  games: GameCard[];
}

export const ratingLabel = (r: Rating): string => strings.rating[r];
export const statusLabel = (s: StatusKind): string => strings.status[s];

export const listGames = (): Promise<Library> => invoke("list_games");
export const setFavourite = (favouriteKey: string, on: boolean): Promise<void> =>
  invoke("set_favourite", { favouriteKey, on });
export const getPrefs = (): Promise<Record<string, unknown>> => invoke("get_prefs");
export const savePrefs = (patch: Record<string, unknown>): Promise<void> =>
  invoke("save_prefs", { patch });

export interface StoreInfo {
  store: string;
  id: string;
  compatibility: Rating;
  problem: string;
  store_details: string;
  patches: string;
  rollback: boolean;
  delisted: boolean;
}

export interface GameDetail {
  name: string;
  description: string;
  released: string;
  notes: string;
  eax_api: string | null;
  eax_versions: string[];
  rating: Rating;
  problem: string;
  stores: StoreInfo[];
  status: StatusKind;
  folder: string | null;
}

export const getGame = (key: string): Promise<GameDetail> => invoke("get_game", { key });

export interface SettingOption {
  label: string;
  help: string;
}

export interface Setting {
  field: string;
  title: string;
  options: SettingOption[];
  selected: number;
}

export const getSettings = (): Promise<Setting[]> => invoke("get_settings");
/** Looks the DSOAL and OpenAL Soft build lists up; slow, so call it after the screen is up. */
export const loadBuilds = (): Promise<void> => invoke("load_builds");
export const chooseSetting = (field: string, index: number): Promise<void> =>
  invoke("choose_setting", { field, index });
export const resetSettings = (): Promise<void> => invoke("reset_settings");
