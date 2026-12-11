<script lang="ts">
  import { clearCache, type CacheInfo } from "../lib/api";
  import { formatBytes } from "../lib/format";
  import { cacheSettings as t } from "../lib/strings";
  import TypedConfirm from "./ui/TypedConfirm.svelte";

  let { info, onclose, ondone }: { info: CacheInfo; onclose: () => void; ondone: (freed: number) => void } = $props();

  let error: string | null = $state(null);
  let deleting = $state(false);

  async function remove() {
    if (deleting) return;
    deleting = true;
    error = null;
    try {
      ondone(await clearCache());
    } catch (e) {
      error = String(e);
      deleting = false;
    }
  }
</script>

<TypedConfirm
  id="cache-title"
  title={t.dialogTitle}
  phrase={t.phrase}
  confirmBefore={t.confirmBefore}
  confirmAfter={t.confirmAfter}
  cancel={t.clearNo}
  want={t.want}
  understand={t.understand}
  ok={t.clearYes}
  working={t.clearing}
  busy={deleting}
  {error}
  onconfirm={remove}
  {onclose}
>
  {#snippet first()}
    <p class="path">{info.path}</p>
    <ul>
      {#each info.items as item (item.label)}
        <li><span>{item.label}</span><span class="size">{formatBytes(item.bytes)}</span></li>
      {/each}
    </ul>
  {/snippet}
  {#snippet second()}
    <p>{t.redownload}</p>
    <p class="warn">{t.offline}</p>
    <p class="warn">{t.prereleases}</p>
  {/snippet}
</TypedConfirm>

<style>
  p { margin: 0; }
  ul { display: grid; gap: 4px; margin: 0; padding: 0; list-style: none; }
  li { display: flex; justify-content: space-between; gap: 12px; }
  .path { overflow-wrap: anywhere; font-family: var(--mono); font-size: var(--fs-small); }
  .size { color: var(--mute); font-variant-numeric: tabular-nums; }
  .warn { color: var(--warn); }
</style>
