// What the game page's status box says. The facts come from the engine's
// checks and the database; only the headlines are written here.

import type { Concern, GameCard, GameDetail, GameStatus } from "./api";
import { detail as t } from "./strings";

export interface Box {
  tone: "ready" | "catch" | "warn" | "blocked" | "none";
  mark: string;
  title: string;
  text: string[];
  /** Shown as a numbered list, one per line. */
  steps: string[];
  /** The database's own extra steps, under a heading. */
  extra: string;
  action: "install" | "installed" | "none";
  disabled: boolean;
  recheck: boolean;
  /** The box already says what's wrong, so the notes tab leaves it out. */
  saysProblem: boolean;
}

const box = (b: Pick<Box, "tone" | "mark" | "title"> & Partial<Box>): Box => ({
  text: [],
  steps: [],
  extra: "",
  action: "none",
  disabled: false,
  recheck: false,
  saysProblem: false,
  ...b,
});

function sentence(c: Concern, game: string): string {
  switch (c.kind) {
    case "config":
      return t.concern.config(game, c.file, c.settings);
    case "eax":
      return c.text;
    case "companion":
      return t.concern.companion(c.name);
    case "api":
      return t.concern.api(c.found, c.used);
    case "no_exe":
      return t.concern.no_exe(c.exe);
    case "no_wine":
    case "no_protontricks":
      return t.concern[c.kind](game);
    case "other":
      return `${c.label}: ${c.value}`;
    default:
      return t.concern[c.kind];
  }
}

export function statusBox(
  card: Pick<GameCard, "name" | "rating" | "status">,
  game: GameDetail,
  status: GameStatus | null,
  error: string | null,
): Box {
  const name = game.name;
  const problem = game.problem ? [game.problem] : [];
  const installed = status ? status.enabled || status.installed.length > 0 : card.status === "enabled";

  if (!installed && card.rating === "unsupported") {
    return box({
      tone: "none",
      mark: "–",
      title: t.nothing,
      text: problem.length ? problem : [t.nothingText(name)],
      extra: game.fix,
      saysProblem: true,
    });
  }
  if (card.status === "not_on_pc") {
    return box({ tone: "none", mark: "–", title: t.away, text: [t.awayText(name)] });
  }
  if (error) {
    return box({ tone: "blocked", mark: "✕", title: t.couldntCheck, text: [error], recheck: true });
  }
  if (!status) {
    return box({ tone: "none", mark: "…", title: t.checking(name) });
  }
  if (installed) {
    return box({
      tone: "ready",
      mark: "✓",
      title: t.done,
      text: status.installed.length ? [t.doneText(status.installed)] : [],
      extra: game.fix,
      action: "installed",
    });
  }

  const install = { action: "install" as const, recheck: true };
  const stopped = { ...install, tone: "blocked" as const, mark: "✕", disabled: true };

  if (status.gate) {
    const [first, ...rest] = status.gate_lines;
    // A single follow-on sentence reads as text; a list of one isn't a list.
    const listed = rest.length > 1;
    return box({
      ...stopped,
      title: t.gate[status.gate](name),
      text: listed ? [first] : status.gate_lines,
      steps: listed ? rest : [],
      saysProblem: status.gate === "not_rolled_back",
    });
  }
  if (status.blocked) {
    const text = status.problem ? [status.problem] : status.failures.map((c) => sentence(c, name));
    return box({ ...stopped, title: t.notReady(name), text });
  }

  const extra = game.fix && !game.rollback ? game.fix : "";
  if (status.warnings.length) {
    const waiting = status.warnings.flatMap((c) => (c.kind === "config" ? c.settings : []));
    // When missing files are all that's wrong, the headline can say what that costs.
    const onlyFiles = status.warnings.every((c) => c.kind === "config");
    const text = status.warnings.map((c) => sentence(c, name));
    if (waiting.length) text.push(t.launchOnce);
    return box({ ...install, tone: "warn", mark: "!", title: onlyFiles ? t.skipped(waiting.length) : t.warning, text, extra });
  }
  if (card.rating === "playable") {
    return box({ ...install, tone: "catch", mark: "!", title: t.catch, text: problem, extra, saysProblem: true });
  }
  return box({
    ...install,
    tone: "ready",
    mark: "✓",
    title: t.ready,
    text: extra ? [t.readyText, ...problem] : [t.readyText],
    extra,
    saysProblem: !!extra,
  });
}
