// Names and choices the schema can't give, ported from the profile editor's
// app.js so the two editors say the same things.

export const LABELS: Record<string, string> = {
  id: "Store ID",
  id_source: "Where the ID came from",
  api: "Audio API",
  exe: "Executable",
  store_details: "Store details",
  extra_exe_folders: "Extra exe folders",
  companion_apps: "Companion apps",
  beta_branch: "Beta branch",
  built_in: "EAX already built in",
  compatibility: "Compatibility",
  alsoft_ini: "alsoft.ini settings",
  only_if: "Only offer when…",
  follow_up: "Follow-up for the player",
  eax: "EAX",
  default_reverb: "Default reverb",
  "default-reverb": "Default reverb",
  versions: "EAX versions",
  tweaks: "Compatibility tweaks",
};

/** A field's label: the table's, else the key as a sentence. */
export const human = (key: string): string =>
  LABELS[key] ?? key.replace(/[_-]/g, " ").replace(/^./, (c) => c.toUpperCase());

/** Where a config file is looked for, as `base:path`. */
export const BASES = [
  "game_exe",
  "game_root",
  "prefix_documents",
  "prefix_appdata",
  "prefix_localappdata",
  "prefix_public_documents",
  "prefix",
] as const;

export const BASE_HELP: Record<string, string> = {
  game_exe: "the folder the game's .exe is in",
  game_root: "the game's top-level install folder",
  prefix_documents: "Documents in the Wine prefix",
  prefix_appdata: "AppData/Roaming in the prefix",
  prefix_localappdata: "AppData/Local in the prefix",
  prefix_public_documents: "Public Documents in the prefix",
  prefix: "the prefix itself (registry files)",
};

/** alsoft.ini keys that take one of a few known values. */
export const ALSOFT_CHOICES: Record<string, string[]> = {
  boost: ["0", "3", "6", "9", "12"],
  sources: ["256", "512", "1024"],
  frequency: ["22050", "44100", "48000", "96000"],
  resampler: ["point", "linear", "spline", "gaussian", "bsinc12", "fast_bsinc12", "bsinc24", "fast_bsinc24"],
  "default-reverb": [
    "Generic", "PaddedCell", "Room", "Bathroom", "Livingroom", "Stoneroom", "Auditorium", "ConcertHall", "Cave",
    "Arena", "Hangar", "CarpetedHallway", "Hallway", "StoneCorridor", "Alley", "Forest", "City", "Mountains",
    "Quarry", "Plain", "ParkingLot", "SewerPipe", "Underwater", "Drugged", "Dizzy", "Psychotic",
  ],
};

/** Fields that hold a paragraph, so they get a text area. */
export const LONG_TEXT = /^(description|notes|reason|problem|fix|store_details|patches|follow_up)$/;
