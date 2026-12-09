<script lang="ts">
  import { onMount } from "svelte";
  import {
    onSubmitUpdate,
    openUrl,
    submitBrowser,
    submitChanged,
    submitCheck,
    submitNeeds,
    submitNoteCheck,
    submitSend,
    type SubmitCheck,
    type SubmitFinding,
    type SubmitNeeds,
    type SubmitPage,
  } from "../lib/api";
  import { browserPick, canAdvance, canCancel, canTick, failedCheck, route, withNote, type Item, type Step } from "../lib/submit";
  import { guard } from "../lib/guard.svelte";
  import { submitText as t } from "../lib/strings";
  import PageHeader from "../components/ui/PageHeader.svelte";
  import ScrollPage from "../components/ui/ScrollPage.svelte";
  import Button from "../components/ui/Button.svelte";
  import Card from "../components/ui/Card.svelte";
  import Stepper from "../components/ui/Stepper.svelte";
  import SubmitChoose from "../components/submit/SubmitChoose.svelte";
  import SubmitCheckStep from "../components/submit/SubmitCheck.svelte";
  import SubmitSend, { type Progress } from "../components/submit/SubmitSend.svelte";
  import SubmitDone from "../components/submit/SubmitDone.svelte";

  // `first` is a profile to put on the list even if it hasn't changed (it was opened from its own page).
  let { first, onclose }: { first?: string; onclose: () => void } = $props();

  let step: Step = $state(0);
  let needs: SubmitNeeds | null = $state(null);
  let checks: SubmitCheck[] = $state([]);
  let ticked: Record<string, boolean> = $state({});
  let acks: Record<string, boolean> = $state({});
  let installTick: Record<string, boolean> = $state({});
  let idsTick: Record<string, boolean> = $state({});
  let notes: Record<string, string> = $state({});
  // What looks personal in each note, asked of Rust a moment after the player stops typing.
  let noteFindings: Record<string, SubmitFinding[]> = $state({});
  const timers: Record<string, ReturnType<typeof setTimeout>> = {};
  let selected = $state("");
  let useBrowser = $state(false);
  let items: Progress[] = $state([]);
  let page: { name: string; page: SubmitPage; later: string[] } | null = $state(null);
  let error: string | null = $state(null);
  let copied = $state<"idle" | "yes" | "no">("idle");

  const way = $derived(needs && route(needs) === "gh" && !useBrowser ? "gh" : "browser");
  const shown = $derived(checks.map((c) => withNote(c, noteFindings[c.id] ?? [])));
  const list = $derived<Item[]>(shown.map((check) => ({ check, ticked: !!ticked[check.id], ack: !!acks[check.id] })));
  const chosen = $derived(shown.filter((c) => ticked[c.id]));

  onMount(() => {
    let off: (() => void) | undefined;
    void onSubmitUpdate((u) => {
      const it = items.find((i) => i.id === u.id);
      if (it && !it.phases.includes(u.phase)) it.phases.push(u.phase);
    }).then((f) => (off = f));
    void load();
    return () => off?.();
  });

  async function load() {
    try {
      needs = await submitNeeds();
      const changed = await submitChanged();
      const ids = first && !changed.includes(first) ? [first, ...changed] : changed;
      checks = await Promise.all(ids.map((id) => submitCheck(id).catch((e) => failedCheck(id, String(e)))));
      for (const c of checks) ticked[c.id] = canTick(c) && (first ? c.id === first : true);
      selected = checks.find((c) => ticked[c.id])?.id ?? checks[0]?.id ?? "";
    } catch (e) {
      error = String(e);
    }
  }

  function noteChanged(id: string, text: string) {
    clearTimeout(timers[id]);
    timers[id] = setTimeout(() => {
      void submitNoteCheck(text).then((f) => (noteFindings[id] = f)).catch(() => (noteFindings[id] = []));
    }, 300);
  }

  function advance() {
    if (step === 0) step = 1;
    else if (step === 1) void send();
  }

  async function send() {
    error = null;
    step = 2;
    guard.sending = true;
    try {
      await sendAll();
    } finally {
      guard.sending = false;
    }
  }

  async function sendAll() {
    if (way === "browser") {
      const id = browserPick(chosen.map((c) => c.id));
      if (!id) return;
      try {
        const p = await submitBrowser(id, !!acks[id]);
        page = { name: checks.find((c) => c.id === id)?.name ?? id, page: p, later: chosen.slice(1).map((c) => c.name) };
        step = 3;
      } catch (e) {
        error = String(e);
        step = 1;
      }
      return;
    }
    items = chosen.map((c) => ({ id: c.id, name: c.name, state: "waiting" as const, phases: [] }));
    for (const it of items) {
      it.state = "running";
      try {
        it.url = await submitSend(it.id, { note: notes[it.id] ?? "", checkedInstall: !!installTick[it.id], checkedIds: !!idsTick[it.id], okPrivate: !!acks[it.id] });
        it.state = "done";
      } catch (e) {
        it.error = String(e);
        it.state = "failed";
      }
    }
    step = 3;
  }

  /** Puts the profiles that didn't go back on the list. */
  function retry() {
    const failed = new Set(items.filter((i) => i.error).map((i) => i.id));
    for (const c of checks) ticked[c.id] = failed.has(c.id);
    selected = [...failed][0] ?? selected;
    step = 1;
  }

  async function copy() {
    try {
      await navigator.clipboard.writeText(page?.page.json ?? "");
      copied = "yes";
    } catch {
      copied = "no";
    }
  }
</script>

<ScrollPage>
  {#snippet header()}
  <PageHeader title={t.title}>
      {#snippet actions()}
        {#if canCancel(step)}<Button onclick={onclose}>{t.cancel}</Button>{/if}
      {/snippet}
    </PageHeader>
  {/snippet}

  <div class="page">
    <Stepper steps={[...t.steps]} current={step} />
    {#if error}<p class="error" role="alert">{error}</p>{/if}

    {#if step === 0}
      <SubmitChoose {checks} bind:ticked {needs} bind:useBrowser />
    {:else if step === 1}
      <SubmitCheckStep checks={chosen} bind:selected bind:acks bind:installTick bind:idsTick bind:notes onnote={noteChanged} />
    {:else if step === 2 && way === "gh"}
      <SubmitSend {items} />
    {:else if step === 3 && page}
      <Card title={t.browser.heading}>
        <p class="body">{t.browser.body(page.name)}</p>
        {#if page.page.replaces}<p class="body">{t.browser.existing}</p>
        {:else if page.page.json}<p class="body">{t.browser.tooLong}</p>{/if}
        {#if page.later.length > 0}<p class="body">{t.browser.later(page.later)}</p>{/if}
        <div class="acts">
          {#if page.page.replaces}
            <Button kind="primary" onclick={() => void copy()}>{copied === "yes" ? t.browser.copied : t.browser.copy}</Button>
            <Button onclick={() => void openUrl(page!.page.url)}>{t.browser.open}</Button>
          {:else}
            <Button kind="primary" onclick={() => void openUrl(page!.page.url)}>{t.browser.open}</Button>
            {#if page.page.json}<Button onclick={() => void copy()}>{copied === "yes" ? t.browser.copied : t.browser.copy}</Button>{/if}
          {/if}
          <Button onclick={onclose}>{t.done.backToEditor}</Button>
        </div>
        {#if copied === "no"}<p class="error">{t.browser.copyFailed}</p>{/if}
      </Card>
    {:else if step === 3}
      <SubmitDone {items} onretry={retry} {onclose} />
    {/if}

    {#if step < 2}
      <div class="bar">
        <span class="msg">{step === 1 ? t.check.nothing : ""}</span>
        {#if step === 1}<Button onclick={() => (step = 0)}>{t.back}</Button>{/if}
        <Button kind="primary" disabled={!canAdvance(step, list)} onclick={advance}>
          {step === 0 ? t.choose.next(chosen.length) : t.check.send(chosen.length)}
        </Button>
      </div>
    {/if}
  </div>
</ScrollPage>

<style>
  .page { padding: 20px 28px 28px; }
  .bar { display: flex; gap: 12px; align-items: center; margin-top: 18px; padding: 14px 18px; border: 1px solid var(--line); border-radius: var(--r-card); background: var(--panel); }
  .msg { margin-right: auto; color: var(--mute); }
  .body { margin: 0 0 10px; color: var(--mute); }
  .acts { display: flex; gap: 10px; margin-top: 12px; }
  .error { color: var(--red); }
</style>
