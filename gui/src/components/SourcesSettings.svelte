<script lang="ts">
  import { onMount } from "svelte";
  import { getSources, setSource, type LibrarySource } from "../lib/api";
  import { sourceSettings as t } from "../lib/strings";
  import Card from "./ui/Card.svelte";
  import Row from "./ui/Row.svelte";
  import Toggle from "./ui/Toggle.svelte";

  let { onsaved }: { onsaved?: () => void } = $props();

  let rows: LibrarySource[] = $state([]);
  let error: string | null = $state(null);

  async function refresh() {
    try {
      rows = await getSources();
    } catch (e) {
      error = String(e);
    }
  }

  async function flip(row: LibrarySource) {
    try {
      await setSource(row.key, !row.on);
      onsaved?.();
      error = null;
    } catch (e) {
      error = String(e);
    }
    await refresh();
  }

  onMount(refresh);
</script>

<div class="sect">
  <h2>{t.heading}</h2>
  <Card>
    <p class="mute">{t.help}</p>
    {#each rows as row (row.key)}
      <Row label={row.label}>
        <Toggle checked={row.on} label={row.label} onchange={() => flip(row)} />
      </Row>
    {/each}
  </Card>
  {#if error}<p class="error" role="alert">{error}</p>{/if}
</div>

<style>
  .sect { display: grid; gap: 10px; }
  h2 { font-size: 15px; font-weight: 600; }
  .mute { margin-bottom: 8px; color: var(--mute); }
  .error { color: var(--red); }
</style>
