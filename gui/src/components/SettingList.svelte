<script lang="ts">
  import type { GameSetting, SettingInfo } from "../lib/api";
  import { detail as t, install as ti } from "../lib/strings";
  import { storeLabel } from "../lib/format";
  import Toggle from "./ui/Toggle.svelte";

  // `live` is the install's own answer for each setting; with it a setting gets a switch.
  let {
    settings,
    store,
    live = null,
    busy = false,
    onset,
  }: {
    settings: SettingInfo[];
    store: string;
    live?: GameSetting[] | null;
    busy?: boolean;
    onset?: (title: string, on: boolean) => void;
  } = $props();
</script>

{#each settings as s, i}
  {@const now = live?.find((x) => x.title === s.title)}
  <div class="item" data-row={now ? "game_setting" : undefined}>
    <div class="name">
      <b>{s.title}</b>
      {#if s.speakers.length}<span class="tag">{t.speakers(s.speakers)}</span>{/if}
      {#if s.store_only}<span class="tag">{t.onlyOn(storeLabel(store))}</span>{/if}
      {#if !s.verified}<span class="tag">{t.unverified}</span>{/if}
      {#if now}
        <span class="switch">
          {#if !now.tickable}<em class="mute">{ti.settingStatus[now.status] ?? ""}</em>{/if}
          <Toggle id={`tick-${i}-${s.title}`} checked={now.ticked} disabled={!now.tickable || busy} label={s.title} onchange={() => onset?.(s.title, !now.ticked)} />
        </span>
      {/if}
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
  .switch { display: inline-flex; gap: 10px; align-items: center; margin-left: auto; }
  em { font-size: var(--fs-small); font-style: normal; }
  .tag { padding: 1px 9px; border: 1px solid var(--line); border-radius: 99px; color: var(--mute); font-size: var(--fs-small); white-space: nowrap; }
  .mute { color: var(--mute); }
  summary { width: max-content; color: var(--mute); cursor: pointer; }
  summary:hover { color: var(--text); }
  .file { display: flex; flex-wrap: wrap; gap: 4px 12px; margin-top: 8px; }
  .mono { font-family: var(--mono); font-size: var(--fs-small); }
  pre { margin-top: 4px; padding: 10px 12px; overflow-x: auto; border-radius: var(--r-input); background: var(--bg); line-height: 1.7; }
</style>
