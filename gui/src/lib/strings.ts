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
