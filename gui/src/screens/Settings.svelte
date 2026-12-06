<script lang="ts">
  import { onMount } from "svelte";
  import { chooseSetting, getSettings, loadBuilds, resetSettings, type Setting } from "../lib/api";
  import { settings as t } from "../lib/strings";
  import EditorSettings from "../components/EditorSettings.svelte";

  let { oneditor }: { oneditor: (enabled: boolean) => void } = $props();

  let rows: Setting[] = $state([]);
  let error: string | null = $state(null);
  let lookingUp = $state(true);
  let asking = $state(false);

  const byField = $derived(new Map(rows.map((r) => [r.field, r])));

  async function refresh() {
    try {
      rows = await getSettings();
    } catch (e) {
      error = String(e);
    }
  }

  async function pick(field: string, index: number) {
    try {
      await chooseSetting(field, index);
      error = null;
    } catch (e) {
      error = String(e);
    }
    await refresh();
  }

  async function reset() {
    asking = false;
    try {
      await resetSettings();
      error = null;
    } catch (e) {
      error = String(e);
    }
    await refresh();
  }

  onMount(async () => {
    await refresh();
    // The saved build choices show now; the lists fill in when GitHub answers.
    try {
      await loadBuilds();
      await refresh();
    } catch (e) {
      error = String(e);
    } finally {
      lookingUp = false;
    }
  });
</script>

<section>
  <h1>{t.title}</h1>
  <p class="mute">{t.intro}</p>
  {#if error}<p class="error" role="alert">{error}</p>{/if}

  {#each t.groups as group}
    <h2>{group.name}</h2>
    <div class="group">
      {#each group.fields as field}
        {@const row = byField.get(field)}
        {#if row}
          <label class="row">
            <span class="name">{row.title}</span>
            <select value={row.selected} onchange={(e) => pick(field, Number(e.currentTarget.value))}>
              {#each row.options as opt, i}<option value={i}>{opt.label}</option>{/each}
            </select>
            <span class="help mute">{row.options[row.selected]?.help}</span>
          </label>
        {/if}
      {/each}
    </div>
    {#if group.name === "Builds" && lookingUp}<p class="mute">{t.loadingBuilds}</p>{/if}
  {/each}

  <EditorSettings onchange={oneditor} />

  <div class="reset">
    {#if asking}
      <span>{t.resetAsk}</span>
      <button onclick={reset}>{t.resetYes}</button>
      <button onclick={() => (asking = false)}>{t.resetNo}</button>
    {:else}
      <button onclick={() => (asking = true)}>{t.reset}</button>
    {/if}
  </div>
</section>

<style>
  section { padding: 22px 28px; max-width: 760px; }
  h1 { font-size: 22px; }
  h2 { margin: 24px 0 8px; font-size: 13px; font-weight: 600; color: var(--mute); }
  .mute { color: var(--mute); }
  .error { margin: 10px 0; color: var(--red); }
  .group { display: grid; border: 1px solid var(--line); border-radius: 9px; background: var(--panel); }
  .row { display: grid; grid-template-columns: 170px 1fr; gap: 4px 14px; align-items: center; padding: 12px 14px; border-bottom: 1px solid var(--line); }
  .row:last-child { border-bottom: 0; }
  .help { grid-column: 2; font-size: 12.5px; }
  button { padding: 7px 10px; border: 1px solid var(--line); border-radius: 8px; background: var(--panel2); color: var(--text); cursor: pointer; }
  .reset { display: flex; gap: 10px; align-items: center; margin-top: 24px; }
</style>
