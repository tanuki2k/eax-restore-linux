<script lang="ts">
  import { editorText } from "../../lib/strings";

  let { problems, json, checking, onjump }: { problems: string[]; json: string; checking: boolean; onjump: (problem: string) => void } = $props();
  const t = editorText.form;
</script>

<aside class="rail">
  <h3>
    {t.problemsCount(problems.length)}
    {#if checking}<span class="mute">{t.checking}</span>{/if}
  </h3>
  {#if problems.length === 0}
    <p class="mute">{t.problemsNone}</p>
  {:else}
    <ul>
      {#each problems as p}
        <li><button class="problem" onclick={() => onjump(p)}>{p}</button></li>
      {/each}
    </ul>
  {/if}
  <h3>{t.preview}</h3>
  <p class="mute small">{t.previewHelp}</p>
  <pre>{json}</pre>
</aside>

<style>
  .rail { position: sticky; top: calc(var(--head-h, 0px) + 8px); max-height: calc(100vh - var(--head-h, 0px) - 24px); overflow: auto; display: grid; gap: 8px; align-content: start; min-width: 0; }
  h3 { margin: 6px 0 0; font-size: 13px; display: flex; gap: 8px; align-items: baseline; }
  .mute { color: var(--mute); font-weight: 400; }
  .small { margin: 0; font-size: 12px; }
  ul { margin: 0; padding: 0; list-style: none; display: grid; gap: 4px; }
  .problem { width: 100%; text-align: left; padding: 6px 8px; border: 1px solid var(--line); border-radius: 7px; background: var(--panel); color: var(--red); font: 12px/1.4 var(--mono); cursor: pointer; overflow-wrap: anywhere; }
  pre { margin: 0; max-height: 40vh; overflow: auto; padding: 10px; border-radius: 8px; background: var(--bg); font: 11.5px/1.5 var(--mono); }
</style>
