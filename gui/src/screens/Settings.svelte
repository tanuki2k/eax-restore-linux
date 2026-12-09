<script lang="ts">
  import Select from "../components/ui/Select.svelte";
  import { onMount } from "svelte";
  import { chooseSetting, getSettings, loadBuilds, resetSettings, type Setting } from "../lib/api";
  import { settings as t } from "../lib/strings";
  import EditorSettings from "../components/EditorSettings.svelte";
  import ArtworkSettings from "../components/ArtworkSettings.svelte";
  import ThemeSettings from "../components/ThemeSettings.svelte";
  import PageHeader from "../components/ui/PageHeader.svelte";
  import ScrollPage from "../components/ui/ScrollPage.svelte";
  import Card from "../components/ui/Card.svelte";
  import Row from "../components/ui/Row.svelte";
  import Button from "../components/ui/Button.svelte";
  import Segmented from "../components/ui/Segmented.svelte";

  let { oneditor, onsaved }: { oneditor: (enabled: boolean) => void; onsaved?: () => void } = $props();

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
      onsaved?.();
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

<ScrollPage>
  {#snippet header()}
  <PageHeader title={t.title}>
      {#snippet actions()}
        {#if asking}
          <span class="mute">{t.resetAsk}</span>
          <Button kind="danger" onclick={reset}>{t.resetYes}</Button>
          <Button onclick={() => (asking = false)}>{t.resetNo}</Button>
        {:else}
          <Button onclick={() => (asking = true)}>{t.reset}</Button>
        {/if}
      {/snippet}
    </PageHeader>
  {/snippet}

  <div class="page">
    <p class="mute">{t.intro}</p>
    {#if error}<p class="error" role="alert">{error}</p>{/if}

    {#each t.groups as group}
      <div class="sect">
        <h2>{group.name}</h2>
        <Card>
          {#each group.fields as field}
            {@const row = byField.get(field)}
            {#if row}
              <Row label={row.title} hint={row.options[row.selected]?.help}>
                {#if row.options.length <= 4}
                  <Segmented
                    label={row.title}
                    options={row.options.map((o, i) => ({ id: String(i), label: t.short[field]?.[o.label] ?? (o.label.startsWith("Latest") ? "Latest" : o.label) }))}
                    value={String(row.selected)}
                    onchange={(id) => pick(field, Number(id))}
                  />
                {:else}
                  <Select value={String(row.selected)} label={row.title} onchange={(v) => pick(field, Number(v))} choices={row.options.map((opt, i) => ({ id: String(i), text: opt.label.startsWith("Latest") ? "Latest" : opt.label }))} />
                {/if}
              </Row>
            {/if}
          {/each}
        </Card>
        {#if group.name === "Builds" && lookingUp}<p class="mute">{t.loadingBuilds}</p>{/if}
      </div>
    {/each}

    <ThemeSettings />

    <ArtworkSettings />

    <EditorSettings onchange={oneditor} />
  </div>
</ScrollPage>

<style>
  .page { display: grid; gap: 22px; max-width: 900px; padding: 24px 28px 40px; }
  .sect { display: grid; gap: 10px; }
  h2 { font-size: 15px; font-weight: 600; }
  .mute { color: var(--mute); }
  .error { color: var(--red); }
</style>
