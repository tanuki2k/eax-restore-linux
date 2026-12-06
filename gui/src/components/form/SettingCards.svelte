<script lang="ts">
  import { SvelteMap } from "svelte/reactivity";
  import SchemaField from "./SchemaField.svelte";
  import ChangesTable from "./ChangesTable.svelte";
  import VerifiedChip from "./VerifiedChip.svelte";
  import Confirm from "../Confirm.svelte";
  import type { Schema } from "../../lib/api";
  import type { FormCtx } from "../../lib/form/ctx";
  import { setAt } from "../../lib/form/paths";
  import { isUnsaved, revertAt } from "../../lib/form/unsaved";
  import { resolveRef } from "../../lib/form/schema";
  import { changeCount, clearVerifiedOnEdit, moveBetween, moveItem, unverifiedCount } from "../../lib/form/settings";
  import { editorText } from "../../lib/strings";

  type Setting = { title?: string; reason?: string; changes?: Record<string, unknown>; only_if?: { stores?: string[]; speakers?: string[] }; verified?: boolean };
  type Kind = "audio_settings" | "optional_settings";

  let { ctx, kind, heading }: { ctx: FormCtx; kind: Kind; heading: string } = $props();
  const t = editorText.form;

  const gc = $derived(ctx.game.game_config as Record<string, unknown> | undefined);
  const items = $derived(((gc?.[kind] ?? []) as Setting[]));
  const files = $derived(((gc?.files ?? {}) as Record<string, { format?: string }>));
  const settingSchema = $derived(
    resolveRef(ctx.root, resolveRef(ctx.root, resolveRef(ctx.root, ctx.root.properties?.game_config).properties?.[kind]).items),
  );
  const fields = ["title", "reason", "follow_up"];

  // Keyed by the setting itself, so a card keeps its state when others move around it.
  const opened = new SvelteMap<object, boolean>();
  const cleared = new SvelteMap<object, boolean>();
  const isOpen = (s: Setting) => opened.get(s) ?? (items.length <= 2 || !s.title);
  let deleting: number | null = $state(null);

  const other = $derived(kind === "audio_settings" ? "optional_settings" : "audio_settings");
  const storeName: Record<string, string> = { steam: "Steam", gog: "GOG" };
  const condition = (s: Setting) =>
    [...(s.only_if?.stores ?? []).map((x) => storeName[x] ?? x), ...(s.only_if?.speakers ?? [])].join(", ");

  // A problem inside a closed card opens it.
  $effect(() => {
    const r = ctx.reveal;
    if (r && r[0] === "game_config" && r[1] === kind && typeof r[2] === "number") {
      const s = items[r[2]];
      if (s) opened.set(s, true);
    }
  });
  function undo(i: number) {
    revertAt(ctx.game, ctx.saved, ["game_config", kind, i]);
    ctx.change();
  }

  function put(list: Setting[]) {
    setAt(ctx.game, ["game_config", kind], list, { keep: true });
    ctx.change();
  }
  function add() {
    put([...items, { title: "", reason: "", changes: {} }]);
    // The list holds its own copy of the new setting, so open that one.
    const now = ((ctx.game.game_config as Record<string, unknown>)[kind] ?? []) as Setting[];
    opened.set(now[now.length - 1], true);
  }
  // Editing what a setting changes, or when it's offered, means nobody has checked it as it now stands.
  function edited(s: Setting, key: "changes" | "only_if") {
    if (clearVerifiedOnEdit(s, key)) cleared.set(s, true);
    ctx.change();
  }
  function setChanges(s: Setting, next: Record<string, unknown>) {
    s.changes = next;
    edited(s, "changes");
  }
  function setVerified(s: Setting, on: boolean) {
    if (on) s.verified = true;
    else delete s.verified;
    cleared.delete(s);
    ctx.change();
  }
  function move(i: number, by: -1 | 1) {
    put(moveItem(items, i, by));
  }
  function transfer(i: number) {
    moveBetween(ctx.game, kind, i);
    ctx.change();
  }
  function remove() {
    if (deleting !== null) put(items.filter((_, j) => j !== deleting));
    deleting = null;
  }
</script>

<section class="block">
  <h3>
    {heading}
    {#if items.length > 0 && unverifiedCount(items) > 0}<span class="pill warn">{t.notVerified(unverifiedCount(items))}</span>{/if}
  </h3>
  {#each items as s, i (s)}
    <div class="card" class:unsaved={isUnsaved(ctx.game, ctx.saved, ["game_config", kind, i])} data-path={JSON.stringify(["game_config", kind, i])}>
      <header>
        <button class="title" aria-expanded={isOpen(s)} onclick={() => opened.set(s, !isOpen(s))}>
          <span class="caret">{isOpen(s) ? "▾" : "▸"}</span>
          {s.title || t.untitled}
        </button>
        {#if condition(s)}<span class="pill">{t.onlyIf(condition(s))}</span>{/if}
        <span class="pill">{t.changesCount(changeCount(s))}</span>
        <VerifiedChip verified={!!s.verified} onchange={(on) => setVerified(s, on)} />
        {#if isUnsaved(ctx.game, ctx.saved, ["game_config", kind, i])}
          <button class="undo" title={t.undoHelp} onclick={() => undo(i)}>{t.undo}</button>
        {/if}
        <button class="icon" aria-label={t.moveUp} title={t.moveUp} disabled={i === 0} onclick={() => move(i, -1)}>↑</button>
        <button class="icon" aria-label={t.moveDown} title={t.moveDown} disabled={i === items.length - 1} onclick={() => move(i, 1)}>↓</button>
      </header>
      {#if cleared.get(s)}<p class="note" role="status">{t.verifiedCleared}</p>{/if}
      <div class="body" class:shut={!isOpen(s)}>
        <div class="grid">
          {#each fields as k (k)}
            {#if settingSchema.properties?.[k]}
              <SchemaField {ctx} schema={settingSchema.properties[k] as Schema} name={k} path={["game_config", kind, i, k]} />
            {/if}
          {/each}
        </div>
        <!-- Any edit inside these boxes reaches this handler after the field has stored it. -->
        <div class="cond" oninput={() => edited(s, "only_if")} onchange={() => edited(s, "only_if")} role="presentation">
          {#if settingSchema.properties?.only_if}
            <SchemaField {ctx} schema={settingSchema.properties.only_if as Schema} name="only_if" path={["game_config", kind, i, "only_if"]} />
          {/if}
        </div>
        <div class="changes" data-path={JSON.stringify(["game_config", kind, i, "changes"])}>
          <div class="flabel">{t.changesLabel}</div>
          <ChangesTable changes={s.changes ?? {}} {files} onchange={(next) => setChanges(s, next)} />
        </div>
        <footer>
          <button onclick={() => transfer(i)}>{kind === "audio_settings" ? t.moveToOptional : t.moveToAudio}</button>
          <button class="danger" onclick={() => (deleting = i)}>{t.deleteSetting}</button>
        </footer>
      </div>
    </div>
  {/each}
  <button class="add" onclick={add}>+ {t.addSetting}</button>
</section>

{#if deleting !== null}
  <Confirm message={t.deleteSettingAsk(items[deleting]?.title || t.untitled)} ok={t.deleteSetting} cancel={t.keep} danger onok={remove} oncancel={() => (deleting = null)} />
{/if}

<style>
  .block { display: grid; gap: 10px; }
  /* Closed cards are hidden, not removed, so a half-filled changes row isn't lost. */
  .body { display: grid; gap: 10px; }
  .body.shut { display: none; }
  h3 { margin: 4px 0 0; font-size: 14px; display: flex; align-items: center; gap: 8px; }
  .card { border: 1px solid var(--line); border-radius: 9px; padding: 10px 12px; display: grid; gap: 10px; }
  header { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .title { flex: 1; min-width: 160px; text-align: left; border: 0; background: none; color: var(--text); font-weight: 600; cursor: pointer; padding: 2px 0; }
  .caret { display: inline-block; width: 1.2em; color: var(--mute); }
  .pill { padding: 2px 9px; border: 1px solid var(--line); border-radius: 999px; font-size: 12px; color: var(--mute); }
  .pill.warn { border-color: var(--brass); color: var(--brass); }
  .note { margin: 0; color: var(--brass); font-size: 12.5px; }
  .flabel { font-size: 12.5px; color: var(--mute); margin-bottom: 4px; }
  footer { display: flex; justify-content: flex-end; gap: 8px; }
  button { padding: 5px 10px; border: 1px solid var(--line); border-radius: 7px; background: var(--panel2); color: var(--text); cursor: pointer; font: inherit; }
  .title { background: none; border: 0; }
  .icon:disabled { opacity: 0.4; cursor: default; }
  .danger { color: var(--red); }
  .card.unsaved { border-color: var(--brass-line); background: var(--brass-bg); }
  .add { justify-self: start; }
</style>
