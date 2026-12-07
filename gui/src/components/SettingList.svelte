<script lang="ts">
  import type { SettingInfo } from "../lib/api";
  import { detail as t } from "../lib/strings";
  import { storeLabel } from "../lib/format";

  let { settings, store }: { settings: SettingInfo[]; store: string } = $props();
</script>

{#each settings as s}
  <div class="item">
    <div class="name">
      <b>{s.title}</b>
      {#if s.speakers.length}<span class="tag">{t.speakers(s.speakers)}</span>{/if}
      {#if s.store_only}<span class="tag">{t.onlyOn(storeLabel(store))}</span>{/if}
      {#if !s.verified}<span class="tag">{t.unverified}</span>{/if}
    </div>
    {#if s.reason}<p class="mute">{s.reason}</p>{/if}
    {#if s.follow_up}<p>{t.followUp}: {s.follow_up}</p>{/if}
    {#if s.files.length}
      <details>
        <summary>{t.edits}</summary>
        {#each s.files as f}
          <p class="file"><span class="mono">{f.name}</span>{#if f.place}<span class="mute">{f.place}</span>{/if}</p>
          <pre class="mono">{f.lines.join("\n")}</pre>
        {/each}
      </details>
    {/if}
  </div>
{/each}

<style>
  .item { display: grid; gap: 3px; padding: 12px 0; border-top: 1px solid var(--line); }
  .item:first-child { padding-top: 0; border-top: 0; }
  .name { display: flex; flex-wrap: wrap; gap: 4px 10px; align-items: center; }
  b { font-weight: 500; }
  .tag { padding: 1px 9px; border: 1px solid var(--line); border-radius: 99px; color: var(--mute); font-size: 12px; white-space: nowrap; }
  .mute { color: var(--mute); }
  summary { width: max-content; color: var(--mute); cursor: pointer; }
  summary:hover { color: var(--text); }
  .file { display: flex; flex-wrap: wrap; gap: 4px 12px; margin-top: 8px; }
  .mono { font-family: var(--mono); font-size: var(--fs-small); }
  pre { margin-top: 4px; padding: 10px 12px; overflow-x: auto; border-radius: var(--r-input); background: var(--bg); line-height: 1.7; }
</style>
