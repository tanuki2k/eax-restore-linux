<script lang="ts">
  import { onMount } from "svelte";
  import { checkAgain, openInstall, queueSoundLog, setChoice, setTick, startRun, type GameCard, type Setup } from "../lib/api";
  import { extras as te, install as t } from "../lib/strings";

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

<section>
  <button class="back" onclick={onback}>← {t.back}</button>

  {#if error && !setup}
    <p class="error" role="alert">{error}</p>
  {:else if !setup}
    <p class="mute">{t.loading}</p>
  {:else}
    <h1>{setup.installed ? t.changeTitle : t.installTitle}</h1>
    <p class="mute">{setup.name}</p>
    {#if error}<p class="error" role="alert">{error}</p>{/if}

    {#if setup.gate}
      <div class="gate">
        {#each setup.gate as line}<p>{line}</p>{/each}
        <button onclick={() => run(() => checkAgain(card.key))} disabled={busy}>{t.checkAgain}</button>
      </div>
    {:else}
      {#if setup.checks.length}
        <h2>{t.before}</h2>
        <ul class="checks">
          {#each setup.checks as c}
            <li class={c.level}>
              <span class="mark" aria-label={t.check[c.level]}>{mark[c.level]}</span>
              <span class="label">{c.label}</span>
              <span class="value mute">{c.value}</span>
            </li>
          {/each}
        </ul>
        <p class="mute verdict">{setup.verdict}</p>
        <button onclick={() => run(() => checkAgain(card.key))} disabled={busy}>{t.checkAgain}</button>
      {/if}

      {#each setup.sections as sec}
        <h2>{sec.title}</h2>
        <div class="group">
          {#each sec.rows as row}
            <label class="row" data-row={row.kind}>
              <span class="name">{row.title}{#if row.detected} <small class="mute">· {t.detected}</small>{/if}</span>
              <select
                value={row.chosen}
                disabled={busy}
                onchange={(e) => run(() => setChoice(card.key, row.kind, Number(e.currentTarget.value)))}
              >
                {#each row.options as opt, i}<option value={i}>{opt.label}</option>{/each}
              </select>
              <span class="help mute">{row.options[row.chosen]?.help}</span>
            </label>
          {/each}
        </div>
      {/each}

      {#each [{ name: t.audio, list: audio }, { name: t.optional, list: optional }] as g}
        {#if g.list.length}
          <h2>{g.name}</h2>
          <div class="group" data-row="game_settings">
            {#each g.list as s}
              <label class="row setting">
                <span class="name">
                  <input
                    type="checkbox"
                    checked={s.ticked}
                    disabled={!s.tickable || busy}
                    onchange={(e) => run(() => setTick(card.key, s.title, e.currentTarget.checked))}
                  />
                  {s.title}
                </span>
                <span class="help mute">
                  {s.reason}
                  {#if !s.tickable}<em>{t.settingStatus[s.status] ?? ""}</em>{/if}
                </span>
              </label>
            {/each}
          </div>
        {/if}
      {/each}

      {#if setup.sound_log !== null}
        <h2>{te.soundLog.title}</h2>
        <div class="group" data-row="sound_log">
          <div class="row">
            <span class="name">{setup.sound_log ? te.soundLog.on : te.soundLog.off}</span>
            <span class="help mute">{te.soundLog.about}</span>
            <button disabled={busy} onclick={toggleSoundLog}>
              {setup.sound_log ? te.soundLog.turnOff : te.soundLog.turnOn}
            </button>
          </div>
        </div>
      {/if}

      <div class="actions">
        <button class="primary" disabled={busy} onclick={() => onreview(setup?.installed ?? false)}>
          {setup.installed ? t.reviewChanges : t.reviewInstall}
        </button>
      </div>
    {/if}
  {/if}
</section>

<style>
  section { padding: 22px 28px 40px; max-width: 820px; }
  h1 { font-size: 22px; }
  h2 { margin: 22px 0 8px; font-size: 13px; font-weight: 600; color: var(--mute); }
  .mute { color: var(--mute); }
  .error { margin: 10px 0; color: var(--red); }
  .back, .gate button, .checks + .verdict + button, .primary {
    padding: 7px 12px; border: 1px solid var(--line); border-radius: 8px; background: var(--panel); cursor: pointer;
  }
  .back { margin-bottom: 18px; }
  .primary { background: var(--brass); border-color: var(--brass); color: #11161a; font-weight: 600; }
  .primary:disabled { opacity: 0.5; cursor: default; }
  .gate { display: grid; gap: 10px; padding: 14px; border: 1px solid var(--line); border-radius: 9px; background: var(--panel); }
  .checks { display: grid; gap: 4px; padding: 0; list-style: none; }
  .checks li { display: grid; grid-template-columns: 22px 150px 1fr; gap: 8px; align-items: baseline; }
  .mark { text-align: center; font-weight: 700; }
  .ok .mark { color: var(--teal); }
  .warn .mark { color: var(--brass); }
  .fail .mark { color: var(--red); }
  .verdict { margin: 10px 0; }
  .group { display: grid; border: 1px solid var(--line); border-radius: 9px; background: var(--panel); }
  .row { display: grid; grid-template-columns: 200px 1fr; gap: 4px 14px; align-items: center; padding: 12px 14px; border-bottom: 1px solid var(--line); }
  .row:last-child { border-bottom: 0; }
  .help { grid-column: 2; font-size: 12.5px; }
  .setting .name { display: flex; gap: 8px; align-items: center; }
  select { padding: 7px 10px; border: 1px solid var(--line); border-radius: 8px; background: var(--panel2); color: var(--text); }
  .actions { margin-top: 24px; }
  :global(.focus) { outline: 2px solid var(--brass); outline-offset: 2px; }
  .row > button { grid-column: 2; justify-self: start; padding: 7px 12px; border: 1px solid var(--line); border-radius: 8px; background: var(--panel2); color: var(--text); cursor: pointer; }
</style>
