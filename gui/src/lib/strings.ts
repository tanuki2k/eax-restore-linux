// Every word a player reads comes from here, so the wording can be reviewed
// in one place. Sentence case; Australian spelling.

export const strings = {
  app: "EAX Restore",
  nav: { library: "Library", installed: "Installed", tools: "Tools", editor: "Editor", settings: "Settings" },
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

export const install = {
  installTitle: "Install the EAX fix",
  changeTitle: "Change settings",
  openInstall: "Install",
  openChange: "Change settings",
  loading: "Looking at the game…",
  failed: "Couldn't open this game.",
  before: "Before you start",
  check: { ok: "OK", warn: "Check", fail: "Problem", unknown: "Not checked" },
  checkAgain: "Check again",
  noInstall: "Install isn't available until this is sorted out.",
  detected: "Detected",
  audio: "Settings needed for EAX",
  optional: "Optional settings, not needed for EAX",
  settingStatus: {
    already: "Already set",
    applied: "Already set by this app",
    missing: "Waiting for the game to create its file",
    absent: "This version doesn't have that file",
    skip: "Doesn't apply here",
    invalid: "Skipped",
  } as Record<string, string>,
  reviewInstall: "Review install",
  reviewChanges: "Review changes",
  back: "Back",
  reviewTitle: "Review",
  changeChoices: "Change choices",
  nothingToChange: "There's nothing to change.",
  start: "Install",
  apply: "Apply changes",
  reviewing: "Getting the review ready…",
} as const;

export const run = {
  installing: "Working on it…",
  working: "Don't close the app until this finishes.",
  steps: { running: "In progress", done: "Done", warned: "Needs a look" },
  notes: "Worth a look",
  yes: "Yes",
  no: "No",
  skip: "Skip",
  secondsLeft: (n: number) => `Carries on in ${n} s`,
  failedTitle: "That didn't finish",
  next: "What to do next",
  settingsFollowUp: "Game settings to check",
  log: "Full log",
  backToLibrary: "Back to library",
  backToGame: "Back to the game",
  uninstall: "Uninstall",
  closeBlocked: "An install is still running. Closing now can leave this game half set up. Wait for it to finish, or quit anyway.",
  quitAnyway: "Quit anyway",
  keepWaiting: "Keep waiting",
} as const;

export const uninstall = {
  title: "Uninstall the EAX fix",
  loading: "Looking for what the install left…",
  files: "These files are removed",
  restores: "the original is put back",
  replaced: "Replaced since the install, so they stay",
  shared: (n: number) =>
    n === 1
      ? "1 other game uses this prefix, so its shared files stay."
      : `${n} other games use this prefix, so its shared files stay.`,
  choices: "Choices",
  go: "Uninstall",
  back: "Back",
} as const;

export const extras = {
  openFolder: "Open game folder",
  soundLog: {
    title: "Sound logging",
    about: "The sound log, dsoal.log, is written to the game's folder each time the game starts. It's mainly for bug reports.",
    on: "On",
    off: "Off",
    turnOn: "Turn on",
    turnOff: "Turn off",
  },
} as const;

export const tools = {
  title: "Tools",
  intro: "Pick a tool, then the game to use it on.",
  pickGame: "Which game?",
  none: "None of your games can use this tool yet.",
  toLibrary: "Go to the Library",
  back: "Back to the tools",
  gameSettings: {
    title: "Game settings",
    blurb: "Turn a game's EAX options and other settings on or off.",
  },
  speakers: {
    title: "Speaker configuration",
    blurb: "Change the speaker setup, along with any of the game's own settings that depend on it.",
  },
  soundLog: {
    title: "Sound logging",
    blurb: "Turn the sound log on or off for a game. It's mainly for bug reports.",
  },
  vcrun: {
    title: "VC++ runtime",
    blurb: "Install the VC++ runtime into a game's prefix on its own, without the rest of the install.",
  },
  eaxUnified: {
    title: "EAX Unified",
    blurb: "Put Creative's EAX Unified into a game's prefix, for a game that looks for Creative's eax.dll.",
  },
  directMusic: {
    title: "DirectMusic",
    blurb: "Put Microsoft's DirectMusic into a game's prefix, for a game whose music is silent without it.",
  },
} as const;

export const editorText = {
  title: "Game profiles",
  intro: "These are the profiles the script and the app read. Change one, check what will be written, then save it.",
  preparing: "Getting the game files…",
  prepareFailed: "Couldn't get the game files.",
  retry: "Try again",
  search: "Search profiles",
  folders: { all: "Games and drafts", games: "Games", drafts: "Drafts" },
  count: (n: number) => (n === 1 ? "1 profile" : `${n} profiles`),
  settings: (n: number, unverified: number) =>
    `${n === 1 ? "1 setting" : `${n} settings`}${unverified > 0 ? `, ${unverified} to verify` : ""}`,
  none: "No profiles match.",
  add: "Add game",
  addName: "Game name",
  addId: "File name",
  addHint: "Lowercase letters, numbers and dashes.",
  create: "Create",
  cancel: "Cancel",
  back: "Back to profiles",
  loading: "Opening the profile…",
  review: "Review changes",
  invalidJson: (why: string) => `This isn't valid JSON yet: ${why}`,
  writeTitle: "Write these changes?",
  noChanges: "Nothing has changed.",
  newFile: "This is a new file.",
  write: "Write file",
  saved: "Saved.",
  problems: "Problems",
  noProblems: "No problems found.",
  notAnObject: "A game profile has to be a JSON object.",
  moveUnsaved: "Write your changes first, or they would be lost.",
  draft: "Draft",
  tag: { changed: "Changed", new: "Not built" },
  tagTitle: (fields: string[]) => (fields.length > 0 ? `Differs from game-database.json in: ${fields.join(", ")}` : "Not in game-database.json yet"),
  rebuild: "Rebuild database",
  rebuilding: "Rebuilding…",
  rebuilt: "Rebuilt game-database.json.",
  stale: (ids: string[]) =>
    `game-database.json still lists ${ids.length === 1 ? "1 game" : `${ids.length} games`} with no file (${ids.join(", ")}), so the next rebuild will drop ${ids.length === 1 ? "it" : "them"}.`,
  moveToDrafts: "Move to drafts",
  moveToDatabase: "Move to database",
  form: {
    viewForm: "Form",
    viewJson: "JSON",
    sections: { overview: "Overview", stores: "Stores", audio: "DSOAL settings", settings: "Game settings" },
    unsupported: "(unsupported)",
    useJson: "Edit this in the JSON view for now.",
    addStore: (store: string) => `Add ${store}`,
    removeStore: (store: string) => `Remove ${store}`,
    removeStoreAsk: (store: string) => `Remove the ${store} block, and everything in it?`,
    remove: "Remove",
    keep: "Keep it",
    preview: "What will be written",
    previewHelp: "Empty fields are left out.",
    problemsNone: "No problems found.",
    problemsCount: (n: number) => (n === 1 ? "1 problem" : `${n} problems`),
    checking: "Checking…",
    moveUp: "Move up",
    moveDown: "Move down",
    removeItem: "Remove",
    addLocation: "Add a place to look",
    addSource: "Add a source",
    addItem: "Add",
    sourceTitle: "Title (optional)",
    sourceUrl: "https://…",
    badUrl: "Start with http:// or https:// and leave out spaces.",
    pathPlaceholder: "Folder/File.ini",
    jsonBlocked: (why: string) => `Fix the JSON first: ${why}`,
  },
} as const;

export const editorSettings = {
  heading: "Profile editor",
  mode: "Editor mode",
  off: "Off",
  on: "On",
  modeHelp: "Adds an Editor page for changing game profiles. Most people don't need it.",
  clone: "Project folder",
  clonePlaceholder: "Leave empty to use the app's own copy",
  cloneHelp: "To edit a separate copy of the project instead of the app's own, enter the folder it's in.",
  use: "Use this folder",
  update: "Update game files",
  updating: "Updating…",
  updateHelp: "Downloads newer game files. Any file you've changed is left as it is.",
  updated: (added: number, updated: number, kept: string[]) =>
    `Added ${added === 1 ? "1 file" : `${added} files`} and updated ${updated}.${
      kept.length > 0 ? ` Left ${kept.length === 1 ? "1 file" : `${kept.length} files`} you've changed: ${kept.join(", ")}.` : ""
    }`,
} as const;
