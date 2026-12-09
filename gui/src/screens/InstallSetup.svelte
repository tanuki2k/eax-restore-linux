<script lang="ts">
  import Select from "../components/ui/Select.svelte";
  import { onMount } from "svelte";
  import { checkAgain, openInstall, queueSoundLog, setChoice, setTick, startRun, type GameCard, type Setup } from "../lib/api";
  import { extras as te, install as t } from "../lib/strings";
  import PageHeader from "../components/ui/PageHeader.svelte";
  import ScrollPage from "../components/ui/ScrollPage.svelte";
  import Card from "../components/ui/Card.svelte";
  import Row from "../components/ui/Row.svelte";
  import Button from "../components/ui/Button.svelte";
  import Stepper from "../components/ui/Stepper.svelte";
  import Toggle from "../components/ui/Toggle.svelte";

  let {
    card,
    onback,
    onreview,
    onrun,
    focus = null,
  }: {
    card: GameCard;
    onback: () => void;
    onreview: (installed: boolean) => void;
    onrun: () => void;
    /** The row to scroll to and mark, when a Tools tile sent the player here. */
    focus?: string | null;
  } = $props();

  let setup: Setup | null = $state(null);
  let error: string | null = $state(null);
  let busy = $state(false);

  const mark = { ok: "✓", warn: "!", fail: "✕", unknown: "–" } as const;

  async function run(work: () => Promise<Setup>) {
    busy = true;
    try {
      setup = await work();
      error = null;
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  onMount(() => run(() => openInstall(card.key)));

  // Once the page has its rows, bring the one a Tools tile named into view.
  let focused = false;
  $effect(() => {
    if (!setup || !focus || focused) return;
    focused = true;
    queueMicrotask(() => {
      const el = document.querySelector(`[data-row="${focus}"]`);
      el?.scrollIntoView({ block: "center" });
      el?.classList.add("focus");
    });
  });

  /** The log switch has no review: it changes one launch option, so it just runs. */
  async function toggleSoundLog() {
    busy = true;
    try {
      await queueSoundLog(card.key);
      await startRun(card.key);
      onrun();
    } catch (e) {
      error = String(e);
      busy = false;
    }
  }

  const settings = $derived<Setup["settings"]>((setup as Setup | null)?.settings ?? []);
  const audio = $derived(settings.filter((s) => s.category === "audio"));
  const optional = $derived(settings.filter((s) => s.category === "optional"));
</script>

<ScrollPage>
  {#snippet header()}
  <PageHeader title={setup ? (setup.installed ? t.changeTitle : t.installTitle) : card.name}>
      {#snippet crumb()}<Button onclick={onback}>← {t.back}</Button>{/snippet}
    </PageHeader>
  {/snippet}

  <div class="page">
    {#if error && !setup}
      <p class="error" role="alert">{error}</p>
    {:else if !setup}
      <p class="mute">{t.loading}</p>
    {:else}
      <Stepper steps={[...t.steps]} current={0} />
      <p class="mute game">{setup.name}</p>
      {#if error}<p class="error" role="alert">{error}</p>{/if}

      {#if setup.gate}
        <Card>
          <div class="gate">
            {#each setup.gate as line}<p>{line}</p>{/each}
            <div><Button onclick={() => run(() => checkAgain(card.key))} disabled={busy}>{t.checkAgain}</Button></div>
          </div>
        </Card>
      {:else}
        <div class="cols">
          <div class="col">
            {#each setup.sections as sec}
              <Card title={sec.title}>
                {#each sec.rows as row}
                  <Row dataRow={row.kind} label={row.title + (row.detected ? ` · ${t.detected}` : "")}>
                      <div class="opt">
                        <Select
                          value={String(row.chosen)}
                          disabled={busy}
                          label={row.title}
                          onchange={(v) => run(() => setChoice(card.key, row.kind, Number(v)))}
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
                  <div data-row="game_settings">
                    {#each g.list as s, i}
                      <Row label={s.title} labelFor={`tick-${g.id}-${i}`}>
                        <div class="opt">
                          <Toggle
                            id={`tick-${g.id}-${i}`}
                            checked={s.ticked}
                            disabled={!s.tickable || busy}
                            label={s.title}
                            onchange={() => run(() => setTick(card.key, s.title, !s.ticked))}
                          />
                          <span class="help">
                            {s.reason}
                            {#if !s.tickable}<em>{t.settingStatus[s.status] ?? ""}</em>{/if}
                          </span>
                        </div>
                      </Row>
                    {/each}
                  </div>
                </Card>
              {/if}
            {/each}

            {#if setup.sound_log !== null}
              <Card title={te.soundLog.title}>
                <div data-row="sound_log">
                  <Row label={setup.sound_log ? te.soundLog.on : te.soundLog.off}>
                    <span class="help">{te.soundLog.about}</span>
                    <Button disabled={busy} onclick={toggleSoundLog}>{setup.sound_log ? te.soundLog.turnOff : te.soundLog.turnOn}</Button>
                  </Row>
                </div>
              </Card>
            {/if}

            <div class="bottom">
              <span class="mute">{t.nothingYet}</span>
              <Button kind="primary" disabled={busy || setup.stopped} onclick={() => onreview(setup?.installed ?? false)}>
                {setup.installed ? t.reviewChanges : t.reviewInstall}
              </Button>
            </div>
          </div>

          <div class="col">
            {#if setup.checks.length}
              <Card title={t.before}>
                <ul class="checks">
                  {#each setup.checks as c}
                    <li class={c.level}>
                      <span class="mark" aria-label={t.check[c.level]}>{mark[c.level]}</span>
                      <span>{c.label}{#if c.value} <span class="mute">{c.value}</span>{/if}</span>
                    </li>
                  {/each}
                </ul>
                <p class="mute verdict">{setup.verdict}</p>
                <Button onclick={() => run(() => checkAgain(card.key))} disabled={busy}>{t.checkAgain}</Button>
              </Card>
            {/if}
          </div>
        </div>
      {/if}
    {/if}
  </div>
</ScrollPage>

<style>
  .page { padding: 24px 28px 40px; }
  .game { margin: -8px 0 16px; }
  .mute { color: var(--mute); }
  .error { margin: 10px 0; color: var(--red); }
  .cols { display: grid; grid-template-columns: minmax(0, 1fr) 330px; gap: 22px; align-items: start; }
  /* minmax(0, …): without it a long folder path widens the column past the window. */
  .col { display: grid; grid-template-columns: minmax(0, 1fr); gap: 18px; align-content: start; }
  .gate { display: grid; gap: 10px; }
  .checks { display: grid; gap: 8px; padding: 0; list-style: none; }
  .checks li { display: grid; grid-template-columns: 22px minmax(0, 1fr); gap: 8px; align-items: baseline; overflow-wrap: anywhere; }
  .mark { text-align: center; font-weight: 700; }
  .ok .mark { color: var(--teal); }
  .warn .mark { color: var(--brass); }
  .fail .mark { color: var(--red); }
  .verdict { margin: 12px 0; }
  .opt { display: grid; justify-items: end; gap: 4px; max-width: 420px; text-align: right; }
  .help { color: var(--mute); font-size: var(--fs-small); }
  .bottom { display: flex; gap: 12px; align-items: center; justify-content: space-between; padding: 14px 18px; border: 1px solid var(--line); border-radius: var(--r-card); background: var(--panel); }
  :global(.focus) { outline: 2px solid var(--brass); outline-offset: 2px; }
</style>
