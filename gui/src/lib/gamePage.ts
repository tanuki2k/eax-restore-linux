// What the game page's status box says. The facts come from the engine's
// checks and the database; only the headlines are written here.

import type { Check, Concern, GameCard, GameDetail, GameStatus, Rating, Setup } from "./api";
import { apiLabel, formatReleased } from "./format";
import { detail as t, strings } from "./strings";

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

/** What state the build is in, after the EAX versions: not a rating, and checked in this order. */
export function eaxNote(rating: Rating, game: Pick<GameDetail, "rollback" | "built_in">): string {
  if (rating === "unsupported") return t.eaxNote.unsupported;
  if (game.rollback) return t.eaxNote.rollback;
  if (game.built_in) return t.eaxNote.builtIn;
  return "";
}

export interface Fact {
  id: "compat" | "released" | "id" | "eax" | "audio" | "restore";
  label: string;
  value: string;
  /** Quieter text after the value. */
  note?: string;
  /** The rating, so the value can take its colour. */
  tone?: Rating;
}

/** The header's facts, in the order the script's game details print them. */
export type FactsOf = Pick<
  GameDetail,
  "released" | "store" | "store_id" | "eax_versions" | "eax_api" | "sound_system" | "restore_with" | "rollback" | "built_in"
>;

export function facts(card: Pick<GameCard, "rating">, game: FactsOf): Fact[] {
  const list: Fact[] = [{ id: "compat", label: t.facts.compat, value: strings.rating[card.rating], tone: card.rating }];
  if (game.released) list.push({ id: "released", label: t.facts.released, value: formatReleased(game.released) });
  if (game.store && game.store_id) list.push({ id: "id", label: t.facts.id, value: game.store_id });
  list.push({ id: "eax", label: t.facts.versions, value: game.eax_versions.join(", ") || t.none, note: eaxNote(card.rating, game) });
  if (game.eax_api) {
    const system = game.sound_system ? ` (${t.soundSystem[game.sound_system] ?? game.sound_system})` : "";
    list.push({ id: "audio", label: t.facts.audio, value: apiLabel(game.eax_api) + system });
  }
  if (game.restore_with) list.push({ id: "restore", label: t.facts.restore, value: game.restore_with });
  return list;
}

/** The link under the header's status: how many checks passed, and how many need a look. */
export function checksLink(checks: Check[]): { text: string; review: number; passed: number } {
  const passed = checks.filter((c) => c.level === "ok").length;
  const review = checks.length - passed;
  return { text: t.checksLink(passed, review), review, passed };
}

export interface RailRow {
  /** The tab the row opens. */
  tab: "restore" | "audio" | "optional";
  /** The row's name as `setChoice` takes it, for a choice row. */
  kind?: string;
  title: string;
  value: string;
  /** Different from what's installed now. */
  changed: boolean;
}

/** One row for each choice the install will use, then the two setting counts. */
export function railRows(setup: Pick<Setup, "sections" | "settings">): RailRow[] {
  const rows: RailRow[] = setup.sections.flatMap((sec) =>
    sec.rows.map((r) => ({
      tab: "restore" as const,
      kind: r.kind,
      title: r.title,
      value: r.options[r.chosen]?.label ?? "",
      changed: r.chosen !== r.original,
    })),
  );
  for (const [category, tab, title] of [
    ["audio", "audio", t.tabs.audio],
    ["optional", "optional", t.tabs.optional],
  ] as const) {
    const list = setup.settings.filter((x) => x.category === category);
    if (list.length) rows.push({ tab, title, value: t.settingsOn(list.filter((x) => x.ticked).length), changed: false });
  }
  return rows;
}
