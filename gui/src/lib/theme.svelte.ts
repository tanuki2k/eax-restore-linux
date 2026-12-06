import { SYSTEM, loadChoice, resolveTheme, saveChoice } from "./theme";
import { DEFAULT_THEME } from "./themes";

/** The player's choice: a theme id, or "system". index.html has already applied it before the first paint. */
export const theme = $state({ choice: loadChoice(localStorage) });

const dark = window.matchMedia("(prefers-color-scheme: dark)");

/** Puts the current choice on the page. The default look is the one with no `data-theme`. */
export function applyTheme(): void {
  const id = resolveTheme(theme.choice, dark.matches);
  if (id === DEFAULT_THEME.id) delete document.documentElement.dataset.theme;
  else document.documentElement.dataset.theme = id;
}

export function setTheme(choice: string): void {
  theme.choice = choice;
  saveChoice(localStorage, choice);
  applyTheme();
}

dark.addEventListener("change", () => {
  if (theme.choice === SYSTEM) applyTheme();
});
