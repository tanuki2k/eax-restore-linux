import type { SubmitCheck, SubmitFinding, SubmitNeeds } from "./api";
import { submitText } from "./strings";

export type { SubmitCheck, SubmitNeeds, SubmitPhase } from "./api";

/** The steps the page walks through, in order: Choose, Check, Send, Done. */
export type Step = 0 | 1 | 2 | 3;

/** A profile with problems can be listed but not ticked. */
export const canTick = (c: SubmitCheck): boolean => c.errors.length === 0;

/** Ready to go: nothing wrong, and anything that looks personal has been checked by the sender. */
export const ready = (c: SubmitCheck, ack: boolean): boolean => canTick(c) && (c.findings.length === 0 || ack);

export interface Item {
  check: SubmitCheck;
  ticked: boolean;
  ack: boolean;
}

/** At least one profile is ticked, and every ticked one is ready. */
export function canSend(items: Item[]): boolean {
  const ticked = items.filter((i) => i.ticked);
  return ticked.length > 0 && ticked.every((i) => ready(i.check, i.ack));
}

/** Pull requests need the GitHub CLI, a sign-in and jq; without all three, the browser. */
export const route = (n: SubmitNeeds): "gh" | "browser" => (n.gh && n.login !== null && n.jq ? "gh" : "browser");

/** The browser can carry one profile: the first ticked. */
export const browserPick = (ticked: string[]): string | null => ticked[0] ?? null;

/** What's found and what's missing, in the words the page shows. */
export function needsNotes(n: SubmitNeeds): { ok: string[]; missing: string[] } {
  const t = submitText.needs;
  const ok: string[] = [];
  const missing: string[] = [];
  if (n.gh) ok.push(t.ghFound);
  else missing.push(t.noGh);
  if (n.gh) {
    if (n.login !== null) ok.push(t.signedIn(n.login));
    else missing.push(t.noLogin);
  }
  if (n.jq) ok.push(t.jqFound);
  else missing.push(t.noJq);
  ok.push(t.goesTo(n.upstream, n.base));
  return { ok, missing };
}

export interface Result {
  id: string;
  url?: string;
  error?: string;
}

export const summary = (rs: Result[]): { sent: number; failed: number } => ({
  sent: rs.filter((r) => r.url).length,
  failed: rs.filter((r) => r.error).length,
});

/** Whether the button for the step can go on: Choose needs a tick, Check needs every ticked profile ready. */
export function canAdvance(step: Step, items: Item[]): boolean {
  if (step === 0) return items.some((i) => i.ticked);
  if (step === 1) return canSend(items);
  return false;
}

/** Cancel is there until the sending starts. */
export const canCancel = (step: number): boolean => step < 2;

/** A changed profile the checks couldn't read is still listed, with the reason, so the player isn't left wondering where it went. */
export const failedCheck = (id: string, why: string): SubmitCheck => ({ id, name: id, errors: [why], findings: [] });

/** The profile's findings plus whatever looks personal in the note, which goes into the pull request as typed. */
export const withNote = (c: SubmitCheck, noteFindings: SubmitFinding[]): SubmitCheck =>
  noteFindings.length === 0 ? c : { ...c, findings: [...c.findings, ...noteFindings] };
