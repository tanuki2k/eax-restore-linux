<script lang="ts">
  import { detail as t } from "../lib/strings";

  /** The warning box on a game's page: what goes wrong, and the extra steps that help. One piece for the Library and the Editor's preview. */
  let { problem, fix = "" }: { problem: string; fix?: string } = $props();
</script>

<div class="issue">
  <h3>{t.knownIssue}</h3>
  <p class="pre">{problem}</p>
  {#if fix}
    <p class="extra"><b>{t.steps}</b></p>
    <p class="pre">{fix}</p>
  {/if}
</div>

<style>
  .issue { padding: 14px 18px; border: 1px solid var(--warn-line); border-radius: var(--r-card); background: color-mix(in srgb, var(--warn) 9%, var(--bg)); }
  h3 { margin-bottom: 4px; font-size: var(--fs-head); font-weight: 600; }
  p { margin: 0; }
  .pre { max-width: 70ch; white-space: pre-line; overflow-wrap: anywhere; }
  .extra { margin-top: 6px; }
  .extra b { font-weight: 600; }
</style>
