// Every word a player reads comes from here, so the wording can be reviewed
// in one place. Sentence case; Australian spelling.

export const strings = {
  app: "EAX Restore",
  nav: { library: "Library", settings: "Settings" },
  rating: {
    verified: "Verified",
    playable: "Playable",
    unsupported: "Unsupported",
    unknown: "Unknown",
  },
  status: {
    enabled: "Enabled",
    ready: "Ready to install",
    not_on_pc: "Not on this PC",
    cant_install: "Can't install",
  },
} as const;

export const library = {
  search: "Search games",
  views: { all: "All games", mine: "My library", patched: "Patched", favourites: "Favourites" },
  sort: { name: "Name", rating: "Rating", year: "Year", status: "Status" },
  grid: "Grid view",
  list: "List view",
  star: "Add to favourites",
  unstar: "Remove from favourites",
  loading: "Loading your games…",
  nothing: "No games match.",
  failed: "Couldn't load your games.",
  retry: "Try again",
  count: (n: number) => (n === 1 ? "1 game" : `${n} games`),
} as const;

export const detail = {
  back: "Back to library",
  loading: "Loading the game…",
  failed: "Couldn't open this game.",
  released: "Released",
  folder: "Folder",
  api: "Audio",
  versions: "EAX versions",
  notes: "Notes",
  problem: "What to expect",
  stores: "Stores",
  store: { steam: "Steam", gog: "GOG" } as Record<string, string>,
  delisted: "No longer sold here",
  rollback: "Can go back to a build with EAX",
  patches: "Patches",
  noRecord: "This game isn't in the database, so there's nothing more to show yet.",
} as const;

export const settings = {
  title: "Settings",
  intro: "These are your defaults for new installs. A game that already has EAX set up keeps its current settings.",
  groups: [
    { name: "Library", fields: ["view"] },
    { name: "Builds", fields: ["dsoal_build", "openal_build"] },
    { name: "Installs", fields: ["over", "speakers", "vcrun"] },
  ],
  loadingBuilds: "Looking up the available builds…",
  reset: "Reset to defaults",
  resetAsk: "Reset all settings to their defaults?",
  resetYes: "Reset",
  resetNo: "Cancel",
  failed: "Couldn't load your settings.",
} as const;
