<script lang="ts">
  import Select from "./ui/Select.svelte";
  import Card from "./ui/Card.svelte";
  import Row from "./ui/Row.svelte";
  import Toggle from "./ui/Toggle.svelte";
  import { setChoice, setTick, type Setup } from "../lib/api";
  import { install as t } from "../lib/strings";

  /** The choices and game settings of one install, shared by the setup page and the review page. */
  let {
    cardKey,
    setup,
    busy,
    run,
  }: { cardKey: string; setup: Setup; busy: boolean; run: (work: () => Promise<Setup>) => void } = $props();

  const audio = $derived(setup.settings.filter((s) => s.category === "audio"));
  const optional = $derived(setup.settings.filter((s) => s.category === "optional"));
</script>

{#each setup.sections as sec}
  <Card title={sec.title}>
    {#each sec.rows as row}
      <Row dataRow={row.kind} label={row.title + (row.detected ? ` · ${t.detected}` : "")}>
        <div class="opt">
          <Select
            value={String(row.chosen)}
            disabled={busy}
            label={row.title}
            onchange={(v) => run(() => setChoice(cardKey, row.kind, Number(v)))}
            choices={row.options.map((opt, i) => ({ id: String(i), text: opt.label }))}
          />
          <span class="help">{row.options[row.chosen]?.help}</span>
        </div>
      </Row>
    {/each}
  </Card>
{/each}

{#each [{ id: "audio", name: t.audio, list: audio }, { id: "optional", name: t.optional, list: optional }] as g}
  {#if g.list.length}
    <Card title={g.name}>
      {#each g.list as s, i}
        <Row label={s.title} labelFor={`tick-${g.id}-${i}`}>
          <div class="opt">
            <Toggle
              id={`tick-${g.id}-${i}`}
              checked={s.ticked}
              disabled={!s.tickable || busy}
              label={s.title}
              onchange={() => run(() => setTick(cardKey, s.title, !s.ticked))}
            />
            <span class="help">
              {s.reason}
              {#if !s.tickable}<em>{t.settingStatus[s.status] ?? ""}</em>{/if}
            </span>
          </div>
        </Row>
      {/each}
    </Card>
  {/if}
{/each}

<style>
  .opt { display: grid; justify-items: end; gap: 4px; max-width: 420px; text-align: right; }
  .help { color: var(--mute); font-size: var(--fs-small); }
</style>
