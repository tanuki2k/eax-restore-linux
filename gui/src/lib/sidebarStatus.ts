/** The lines at the foot of the sidebar: which builds are used and what the scan found. */
export interface StatusRow {
  label: string;
  value: string;
}

export function sidebarStatus(s: { build?: string | null; dsoal: string | null; openal: string | null; games: { store: string | null; via: string | null }[] }): StatusRow[] {
  // The scan names a launcher only for Lutris, Bottles and Faugus; a GOG copy
  // without one is Heroic's.
  const count = (store: string) => s.games.filter((g) => g.store === store && g.via === null).length;
  const found = (n: number) => (n === 0 ? "No games found" : `${n} ${n === 1 ? "game" : "games"}`);
  return [
    { label: "DSOAL", value: s.dsoal || "Latest" },
    { label: "OpenAL Soft", value: s.openal || "Latest" },
    { label: "Steam", value: found(count("steam")) },
    { label: "Heroic", value: found(count("gog")) },
    ...(s.build ? [{ label: "Build", value: s.build }] : []),
  ];
}
