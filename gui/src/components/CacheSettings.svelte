<script lang="ts">
  import { onMount } from "svelte";
  import { cacheInfo, openPlace, type CacheInfo } from "../lib/api";
  import { formatBytes } from "../lib/format";
  import { guard } from "../lib/guard.svelte";
  import { cacheSettings as t } from "../lib/strings";
  import Card from "./ui/Card.svelte";
  import Row from "./ui/Row.svelte";
  import Button from "./ui/Button.svelte";

  let info = $state<CacheInfo | null>(null);
  let error: string | null = $state(null);
  // `info` goes to the dialog Settings draws, outside this page's size container, and `note` is what it said.
  let { note = null, onask }: { note?: string | null; onask: (info: CacheInfo) => void } = $props();

  const total = $derived((info as CacheInfo | null)?.items.reduce((sum, i) => sum + i.bytes, 0) ?? 0);

  async function refresh() {
    try {
      info = await cacheInfo();
    } catch (e) {
      error = String(e);
    }
  }

  async function open() {
    try {
      await openPlace("cache");
      error = null;
    } catch (e) {
      error = String(e);
    }
  }

  onMount(refresh);
</script>

<div class="sect">
  <h2>{t.heading}</h2>
  <Card>
    <p class="mute">{t.help}</p>
    <Row label={t.location} hint={info?.path}>
      <Button onclick={open}>{t.open}</Button>
    </Row>
    {#each info?.items ?? [] as item (item.label)}
      <Row label={item.label} hint={item.hint || undefined}><span class="size">{formatBytes(item.bytes)}</span></Row>
    {/each}
    <Row label={t.total}>
      <span class="size">{formatBytes(total)}</span>
      <Button kind="danger" disabled={!info || guard.sending} onclick={() => info && onask(info)}>{t.clear}</Button>
    </Row>
  </Card>
  {#if note}<p class="mute" role="status">{note}</p>{/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
</div>

<style>
  .sect { display: grid; gap: 10px; }
  h2 { font-size: 15px; font-weight: 600; }
  .mute { color: var(--mute); }
  p.mute:first-child { margin-bottom: 8px; }
  .size { font-variant-numeric: tabular-nums; }
  .error { color: var(--red); }
</style>
