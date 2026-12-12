import type { RunSnapshot } from "./api";

export type StepState = "done" | "running" | "warned";

/**
 * How each step looks: done, warned (not ticked off), or, for the last step
 * while there is no result yet, running.
 */
export function stepStates(s: RunSnapshot): StepState[] {
  return s.steps.map((step, i) => {
    if (step.warned) return "warned";
    return i === s.steps.length - 1 && !s.result ? "running" : "done";
  });
}

/**
 * How far along the bar is, 0 to 1. An install knows its steps ahead, so the
 * bar counts finished steps (the running one as half) out of all of them.
 * Without a plan the bar fills quickly at first and slows. Only a result
 * takes it to the end.
 */
export function progress(s: RunSnapshot): number {
  if (s.result) return 1;
  const n = s.steps.length;
  if (s.pending) return n === 0 ? 0 : (n - 0.5) / (n + s.pending.length);
  return n / (n + 3);
}
