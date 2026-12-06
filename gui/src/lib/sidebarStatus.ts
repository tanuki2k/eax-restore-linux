/** The three lines at the foot of the sidebar: which OpenAL Soft build is used and what the scan found. */
export interface StatusRow {
  label: string;
  value: string;
}

export function sidebarStatus(s: { openal: string | null; games: { store: string | null; via: string | null }[] }): StatusRow[] {
  const count = (launcher: string) => s.games.filter((g) => g.store === launcher || g.via === launcher).length;
  const found = (n: number) => (n === 0 ? "No games found" : `${n} ${n === 1 ? "game" : "games"}`);
  return [
    { label: "OpenAL Soft", value: s.openal && s.openal !== "" ? s.openal : "Latest" },
    { label: "Steam", value: found(count("steam")) },
    { label: "Heroic", value: found(count("heroic")) },
  ];
}
