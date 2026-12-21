import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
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
  api: string | null;
  /** The EAX versions the game supports as the database lists them ("1.0", "2.0"); empty when it lists none. */
  eax_versions: string[];
  rating: Rating;
  status: StatusKind;
  favourite: boolean;
  art: string | null;
  /** A small square icon for the list view, when the store has one. */
  icon: string | null;
  /** A live install of a game the database doesn't list. */
  manual?: boolean;
}

export interface Library {
  games: GameCard[];
}

export const ratingLabel = (r: Rating): string => strings.rating[r];
export const statusLabel = (s: StatusKind): string => strings.status[s];

export const listGames = (): Promise<Library> => invoke("list_games");
/** Asks for a newer game database; true when it changed (the list then reloads on its own). */
export const refreshDatabase = (): Promise<boolean> => invoke("refresh_database");
export const setFavourite = (favouriteKey: string, on: boolean): Promise<void> =>
  invoke("set_favourite", { favouriteKey, on });
export const getPrefs = (): Promise<Record<string, unknown>> => invoke("get_prefs");
export interface LibrarySource {
  key: string;
  label: string;
  on: boolean;
}
export const getSources = (): Promise<LibrarySource[]> => invoke("get_sources");
export const setSource = (key: string, on: boolean): Promise<void> => invoke("set_source", { key, on });
export interface CacheInfo {
  path: string;
  items: { label: string; hint: string; bytes: number }[];
}
export const cacheInfo = (): Promise<CacheInfo> => invoke("cache_info");
/** Empties the cache; the bytes freed. */
export const clearCache = (): Promise<number> => invoke("clear_cache");
export const openPlace = (place: "cache" | "logs" | "settings"): Promise<void> => invoke("open_place", { place });
export const savePrefs = (patch: Record<string, unknown>): Promise<void> =>
  invoke("save_prefs", { patch });

export interface FileChange {
  name: string;
  /** Where the file is, in words; empty when the database doesn't say. */
  place: string;
  lines: string[];
}

export interface SettingInfo {
  title: string;
  reason: string;
  follow_up: string;
  verified: boolean;
  speakers: string[];
  store_only: boolean;
  files: FileChange[];
}

/** What the database says about the copy being looked at, and only its store. */
export interface GameDetail {
  name: string;
  in_database: boolean;
  description: string;
  released: string;
  notes: string;
  eax_api: string | null;
  eax_versions: string[];
  sound_system: string | null;
  restore_with: string | null;
  store: string | null;
  store_id: string;
  delisted: boolean;
  store_details: string;
  /** The publisher's official updates (with a version) come first, then the community patches. */
  patches: { title: string; description: string; url: string; version: string; official: boolean }[];
  problem: string;
  fix: string;
  rollback: boolean;
  built_in: boolean;
  audio_settings: SettingInfo[];
  optional_settings: SettingInfo[];
  openal: { section: string; key: string; value: string; help: string }[];
  openal_verified: boolean;
  eax_unified: boolean;
  directmusic: boolean;
  sources: { title: string; url: string }[];
}

/** A check that needs a look, as the facts a sentence is made from. */
export type Concern =
  | { kind: "config"; file: string; settings: string[] }
  | { kind: "eax"; text: string }
  | { kind: "companion"; name: string }
  | { kind: "api"; found: string; used: string }
  | { kind: "no_exe"; exe: string }
  | { kind: "shared_prefix" | "ntfs" | "no_launcher" | "no_wine" | "no_protontricks" }
  | { kind: "other"; label: string; value: string };

/** What this PC says about the game: the engine's checks and where things are. */
export interface GameStatus {
  gate: "no_prefix" | "linux_build" | "not_rolled_back" | null;
  gate_lines: string[];
  /** On the build its rollback leads to, so the known issue is behind it. */
  on_rollback_build: boolean;
  problem: string | null;
  blocked: boolean;
  checks: Check[];
  warnings: Concern[];
  failures: Concern[];
  /** The library counts the fix as installed. */
  enabled: boolean;
  installed: string[];
  /** The newest builds, when swapping them in would change this install. */
  update: string | null;
  folder: string;
  prefix: string | null;
  /** How a retail copy (one with no store id) was recognised; null for a store's copy. */
  identified: { by: "markers" | "exe"; files: string[] } | null;
}

export interface PrefixPlan {
  path: string | null;
  bytes: number;
  launcher: string;
  blocked: string | null;
  installed: boolean;
  shared_with: string[];
}
export const prefixPlan = (key: string): Promise<PrefixPlan> => invoke("prefix_plan", { key });
export const deletePrefix = (key: string): Promise<void> => invoke("delete_prefix", { key });
export const getGame = (key: string): Promise<GameDetail> => invoke("get_game", { key });
export const gameStatus = (key: string, again = false): Promise<GameStatus> => invoke("game_status", { key, again });
export const openSource = (key: string, index: number): Promise<void> => invoke("open_source", { key, index });
export const openPatch = (key: string, index: number): Promise<void> => invoke("open_patch", { key, index });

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

// ---- Install, change and uninstall ----

export interface SetupOption {
  label: string;
  help: string;
}

export interface SetupRow {
  /** The row's name, as `setChoice` takes it. */
  kind: string;
  title: string;
  options: SetupOption[];
  chosen: number;
  original: number;
  detected: boolean;
}

export interface SetupSection {
  title: string;
  rows: SetupRow[];
}

export interface Check {
  level: "ok" | "warn" | "fail" | "unknown";
  label: string;
  value: string;
}

export interface GameSetting {
  title: string;
  category: "audio" | "optional";
  reason: string;
  follow_up: string;
  ticked: boolean;
  tickable: boolean;
  status: "offer" | "already" | "applied" | "missing" | "absent" | "skip" | "invalid";
}

export interface Setup {
  key: string;
  name: string;
  installed: boolean;
  /** Why there's nothing to choose yet, in the engine's own words. */
  gate: string[] | null;
  problem: string | null;
  /** There's nothing to review until what the checks found is fixed. */
  stopped: boolean;
  verdict: string;
  checks: Check[];
  sections: SetupSection[];
  settings: GameSetting[];
  /** Whether sound logging is on; null when this game has no switch for it. */
  sound_log: boolean | null;
  /** The log has a Basic and a Full level for this game. */
  sound_log_levels: boolean;
  sound_log_level: "basic" | "full";
  /** An installed game has changes to apply. */
  changed: boolean;
}

export interface ReviewLine {
  label: string;
  value: string;
}

export interface Review {
  title: string;
  heading: string;
  lines: ReviewLine[];
  caution: boolean;
  nothing_to_do: boolean;
}

export interface UninstallOption {
  id: "put_back_settings" | "remove_override" | "turn_off_sound_log" | "remove_vcrun";
  label: string;
  on: boolean;
}

export interface UninstallReview {
  files: { path: string; restores: boolean }[];
  replaced: string[];
  shared_with: number;
  options: UninstallOption[];
}

export interface RunStep {
  title: string;
  details: string[];
  warned: boolean;
}

export interface RunQuestion {
  text: string;
  ask: string;
  countdown_secs: number | null;
  /** Waiting for the player to close something; the only answer is Skip. */
  waiting: boolean;
}

export interface RunResult {
  ok: boolean;
  title: string;
  next: string[];
  settings: { title: string; follow_up: string }[];
  lines: string[];
  log: string | null;
}

export interface RunSnapshot {
  key: string;
  steps: RunStep[];
  /** The steps still to come; null when the run has no plan. */
  pending: string[] | null;
  notes: string[];
  question: RunQuestion | null;
  result: RunResult | null;
}

export type Answer = "yes" | "no" | "timed_out";

/** What a picked folder turned out to be: a listed game's page, or a game of its own. */
export type OpenedFolder = ({ kind: "listed"; key: string }) | ({ kind: "unlisted" } & Setup) | { kind: "choose"; launchers: string[] };
/** `launcher` names the one to use when the folder is in more than one; without it, those come back as `choose`. */
export const openFolderGame = (path: string, launcher?: string): Promise<OpenedFolder> => invoke("open_folder_game", { path, launcher: launcher ?? null });
/** A game added to a launcher by hand that the Library doesn't list; `folder` goes to `openFolderGame`. */
export type LauncherGame = { name: string; launcher: string; folder: string; icon: string | null };
export const launcherGames = (): Promise<LauncherGame[]> => invoke("launcher_games");
export const openInstall = (key: string): Promise<Setup> => invoke("open_install", { key });
export const getSetup = (key: string): Promise<Setup> => invoke("get_setup", { key });
export const setChoice = (key: string, row: string, index: number): Promise<Setup> =>
  invoke("set_choice", { key, row, index });
export const setTick = (key: string, title: string, on: boolean): Promise<Setup> =>
  invoke("set_tick", { key, title, on });
export const setSoundLog = (key: string, on: boolean): Promise<Setup> => invoke("set_sound_log", { key, on });
export const checkAgain = (key: string): Promise<Setup> => invoke("check_again", { key });
export const closeInstall = (key: string): Promise<void> => invoke("close_install", { key });
export const reviewInstall = (key: string): Promise<Review> => invoke("review_install", { key });
export const reviewApply = (key: string): Promise<Review> => invoke("review_apply", { key });
export const reviewUninstall = (key: string): Promise<UninstallReview> =>
  invoke("review_uninstall", { key });
export const setUninstallOption = (
  key: string,
  option: UninstallOption["id"],
  on: boolean,
): Promise<UninstallReview> => invoke("set_uninstall_option", { key, option, on });
/** Around a batch of runs: launchers they close stay closed until released, then reopen once. */
export const holdLaunchers = (): Promise<void> => invoke("hold_launchers");
export const releaseLaunchers = (): Promise<void> => invoke("release_launchers");
export const startRun = (key: string): Promise<void> => invoke("start_run", { key });
export const answerQuestion = (answer: Answer): Promise<void> =>
  invoke("answer_question", { answer });
export const runSnapshot = (): Promise<RunSnapshot | null> => invoke("run_snapshot");
export const dismissRun = (): Promise<void> => invoke("dismiss_run");
export const quitNow = (): Promise<void> => invoke("quit_now");

/** Calls back with each snapshot of a run; the returned function stops listening. */
export async function onRunUpdate(cb: (s: RunSnapshot) => void): Promise<() => void> {
  return listen<RunSnapshot>("run-update", (e) => cb(e.payload));
}
/** The library on screen is out of date: a run has just finished. */
export async function onLibraryStale(cb: () => void): Promise<() => void> {
  return listen("library-stale", () => cb());
}
/** The player tried to close the window with a run going. */
export async function onCloseBlocked(cb: () => void): Promise<() => void> {
  return listen("close-blocked", () => cb());
}

/** Whether a SteamGridDB key is saved; the key itself never comes back. */
export const getArtKey = (): Promise<boolean> => invoke("get_art_key");
/** Saves the key, or removes it when blank. Resolves to whether one is set now. */
export const setArtKey = (key: string): Promise<boolean> => invoke("set_art_key", { key });

/** What PCGamingWiki says about a game, as suggestions for its profile. */
export interface PcgwFacts {
  title: string;
  url: string;
  description: string | null;
  released: string | null;
  steam: number | null;
  gog: number | null;
  eax: boolean | null;
  eax_notes: string | null;
}
/** Reads the wiki page called `title`; `name` is the profile's name, which the description starts with. */
export const pcgwFind = (name: string, title: string): Promise<PcgwFacts> => invoke("pcgw_find", { name, title });
/** Downloads covers no launcher has; resolves with how many arrived. */
export const fetchCovers = (): Promise<number> => invoke("fetch_covers");
/** This build's number as the sidebar shows it. */
export const appBuild = (): Promise<string | null> => invoke("app_build");
/** What the welcome dialog remembers this build by: a nightly's number, else the version (which names its notes). */
export interface AppIdentity { key: string; label: string; version: string | null }
export const appIdentity = (): Promise<AppIdentity> => invoke("app_identity");
/** A newer build: `id` is what a dismissal remembers, `canInstall` whether this copy can replace itself. */
export interface UpdateOffer {
  id: string;
  label: string;
  can_install: boolean;
}
/** The newer build, or null when there is none to offer. */
export const checkUpdate = (): Promise<UpdateOffer | null> => invoke("check_update");
export const installUpdate = (): Promise<void> => invoke("install_update");
export const cancelUpdate = (): Promise<void> => invoke("cancel_update");
export const restartApp = (): Promise<void> => invoke("restart_app");
export const openReleasesPage = (): Promise<void> => invoke("open_releases_page");
/** A cover SteamGridDB offers for a profile: the saved preview, the full picture's address and its community score. */
export interface CoverChoice {
  thumb: string;
  url: string;
  score: number;
}
/** The best-rated covers for a profile, best first. Rejects with a sentence for the player when it can't. */
export const coverCandidates = (folder: string, id: string): Promise<CoverChoice[]> => invoke("cover_candidates", { folder, id });
/** Keeps one of the offered covers for a profile. */
export const pickCover = (folder: string, id: string, url: string): Promise<void> => invoke("pick_cover", { folder, id, url });
/** Goes back to the automatic cover. */
export const resetCover = (folder: string, id: string): Promise<void> => invoke("reset_cover", { folder, id });
/** The same for the Editor's profiles. */
export const fetchEditorCovers = (): Promise<number> => invoke("fetch_editor_covers");

export const setSoundLogLevel = (key: string, level: "basic" | "full"): Promise<Setup> => invoke("set_sound_log_level", { key, level });
export const queueSoundLog = (key: string): Promise<void> => invoke("queue_sound_log", { key });
export const queueUpdateBuilds = (key: string): Promise<void> => invoke("queue_update_builds", { key });

export interface MusicGame {
  key: string;
  engine: "DSOAL" | "OpenAL Soft";
  state: "installed" | "missing" | "no_prefix";
  parts: number;
  dsound: boolean;
}
export const directMusicSurvey = (): Promise<{ games: MusicGame[]; parts: string[] }> => invoke("directmusic_survey");
export const queueDirectMusic = (key: string): Promise<void> => invoke("queue_directmusic", { key });
export type BulkTool = "vcrun" | "eax_unified" | "sound_log" | "update_builds";
export type LogLevel = "basic" | "full";
export interface BulkGame {
  key: string;
  state: "have" | "lack" | "blocked";
  why: "no_prefix" | "no_launcher" | null;
  /** The sound log's level while it's on. */
  level: LogLevel | null;
  /** The game has DSOAL's log, so the level can be chosen. */
  levels: boolean;
  /** What the sound logs in the game folder take up. */
  log_bytes: number;
  /** The update table: the builds the game has now. */
  installed: string | null;
  /** The update table: the builds it would get. */
  newest: string | null;
}
export interface LogsDeleted {
  files: number;
  bytes: number;
  failed: number;
}
export const bulkSurvey = (tool: BulkTool): Promise<BulkGame[]> => invoke("bulk_survey", { tool });
export const queueBulk = (tool: BulkTool, action: "add" | "remove", key: string, level?: LogLevel): Promise<void> =>
  invoke("queue_bulk", { tool, action, key, level: level ?? null });
export const deleteLogs = (keys: string[]): Promise<LogsDeleted> => invoke("delete_logs", { keys });
export const openFolder = (key: string, prefix = false): Promise<void> => invoke("open_folder", { key, prefix });

// ---- Editor mode

export interface EditorState {
  enabled: boolean;
  clone: string | null;
  /** The game files are there to edit. */
  ready: boolean;
  /** The game files are there to build from: build tags, Rebuild database and Move are on offer. */
  tools: boolean;
  /** The clone's checked-out branch. */
  branch: string | null;
}

export interface EditorPreview {
  diff: string;
  same: boolean;
  new_file: boolean;
}

export interface EditorSaved {
  errors: string[];
  json: string;
}

export interface FetchReport {
  added: number;
  updated: number;
  kept: string[];
}

export const getEditor = (): Promise<EditorState> => invoke("get_editor");
export const setEditor = (enabled: boolean, clone: string | null): Promise<EditorState> =>
  invoke("set_editor", { enabled, clone });
export const prepareEditor = (): Promise<boolean> => invoke("prepare_editor");
export const updateGameFiles = (): Promise<FetchReport> => invoke("update_game_files");
export const editorGames = (): Promise<import("./editor").EditorRow[]> => invoke("editor_games");
export const editorGame = (folder: string, id: string): Promise<Record<string, unknown>> =>
  invoke("editor_game", { folder, id });
export const editorPreview = (folder: string, id: string, game: unknown): Promise<EditorPreview> =>
  invoke("editor_preview", { folder, id, game });
export const editorSave = (folder: string, id: string, game: unknown): Promise<EditorSaved> =>
  invoke("editor_save", { folder, id, game });
export const editorNew = (id: string, name: string, store?: string, storeId?: number): Promise<EditorSaved> =>
  invoke("editor_new", { id, name, store, storeId });
export const installedTitles = (): Promise<import("./editor").InstalledTitle[]> => invoke("installed_titles");
/** Resolves with the build's warnings. Refuses with a list of {@link import("./editor").EditorProblem}. */
export const rebuildDatabase = (): Promise<void> => invoke("rebuild_database");
export const editorStale = (): Promise<string[]> => invoke("editor_stale");
/** Deletes a profile's file. */
export const editorDelete = (folder: string, id: string): Promise<void> => invoke("editor_delete", { folder, id });
export const editorMove = (id: string, from: string, to: string): Promise<void> =>
  invoke("editor_move", { id, from, to });

/** data/schema.json, as the forms read it. */
// eslint-disable-next-line @typescript-eslint/no-explicit-any
export type Schema = Record<string, any>;
/** Picked files as marker paths, from the folder that holds the exe. */
export const markerPaths = (picked: string[], exe: string): Promise<string[]> => invoke("marker_paths", { picked, exe });
export const editorSchema = (): Promise<Schema> => invoke("editor_schema");
export const editorValidate = (folder: string, game: unknown): Promise<string[]> => invoke("editor_validate", { folder, game });

// ---- Submit: sending profiles to the project

export interface SubmitNeeds {
  gh: boolean;
  login: string | null;
  jq: boolean;
  upstream: string;
  base: string;
}
export interface SubmitFinding {
  where: string;
  value: string;
  why: string;
}
export interface SubmitCheck {
  id: string;
  name: string;
  errors: string[];
  findings: SubmitFinding[];
}
export type SubmitPhase = "fork" | "branch" | "file" | "database" | "pull";
export interface SubmitPage {
  url: string;
  json: string | null;
  /** The project already has this profile: GitHub's edit page opens and the player pastes the profile over the old text. */
  replaces: boolean;
}
export interface SubmitOptions {
  note: string;
  checkedInstall: boolean;
  checkedIds: boolean;
  okPrivate: boolean;
}

export const submitNeeds = (): Promise<SubmitNeeds> => invoke("submit_needs");
export const submitChanged = (): Promise<string[]> => invoke("submit_changed");
export const submitCheck = (id: string): Promise<SubmitCheck> => invoke("submit_check", { id });
/** Sends one saved profile; resolves to the pull request's address. */
export const submitSend = (id: string, o: SubmitOptions): Promise<string> =>
  invoke("submit_send", { id, note: o.note, checkedInstall: o.checkedInstall, checkedIds: o.checkedIds, okPrivate: o.okPrivate });
export const submitBrowser = (id: string, okPrivate: boolean): Promise<SubmitPage> => invoke("submit_browser", { id, okPrivate });
/** What looks personal in the note. */
export const submitNoteCheck = (note: string): Promise<SubmitFinding[]> => invoke("submit_note_check", { note });
export const openUrl = (url: string): Promise<void> => invoke("open_url", { url });
/** A phase of the profile being sent has finished. */
export async function onSubmitUpdate(cb: (u: { id: string; phase: SubmitPhase }) => void): Promise<() => void> {
  return listen<{ id: string; phase: SubmitPhase }>("submit-update", (e) => cb(e.payload));
}

/** Bytes downloaded so far and the total, when the server gave one, while an update downloads. */
export const onUpdateProgress = (f: (done: number, total: number | null) => void): Promise<() => void> =>
  listen<[number, number | null]>("update-progress", (e) => f(e.payload[0], e.payload[1]));
