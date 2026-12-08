<script lang="ts">
  import SchemaField from "./SchemaField.svelte";
  import Field from "./Field.svelte";
  import Chips from "./Chips.svelte";
  import Choice from "./Choice.svelte";
  import Switch from "./Switch.svelte";
  import Optional from "./Optional.svelte";
  import ChangesEditor from "./ChangesEditor.svelte";
  import type { FormCtx } from "../../lib/form/ctx";
  import { pathKey, type Path } from "../../lib/form/paths";
  import { isUnsaved, revertAt } from "../../lib/form/unsaved";
  import { keeps } from "../../lib/form/visible";
  import { setSpeakers, speakersOf, SPEAKERS } from "../../lib/form/layout";
  import { clearVerifiedOnEdit } from "../../lib/form/settings";
  import { property, resolveRef } from "../../lib/form/schema";
  import { editorText } from "../../lib/strings";
  import type { Setting } from "../../lib/form/ctx";

  type Kind = "audio_settings" | "optional_settings";
  let {
    ctx,
    kind,
    s,
    i,
    count,
    onmove,
    ontransfer,
    ondelete,
  }: { ctx: FormCtx; kind: Kind; s: Setting; i: number; count: number; onmove: (by: -1 | 1) => void; ontransfer: () => void; ondelete: () => void } = $props();
  const t = editorText.form;

  const path = $derived(["game_config", kind, i] as Path);
  const schema = $derived(resolveRef(ctx.root, property(ctx.root, ctx.root, "game_config", kind).items as never));
  const files = $derived(((ctx.game.game_config as { files?: Record<string, { format?: string }> } | undefined)?.files ?? {}));
  const unsaved = $derived(isUnsaved(ctx.game, ctx.saved, path));
  const twoStores = $derived(Object.keys((ctx.game.stores ?? {}) as object).length > 1);
  let asked = $state(false);
  const sometimes = $derived(asked || !!s.only_if);
  let cleared = $state(false);

  const mark = (...rest: (string | number)[]) => (isUnsaved(ctx.game, ctx.saved, [...path, ...rest]) ? ("box" as const) : ("none" as const));

  // Editing what a setting changes, or when it's offered, means nobody has checked it as it now stands.
  function edited(key: "changes" | "only_if") {
    if (clearVerifiedOnEdit(s, key)) cleared = true;
    ctx.change();
  }
  function verify() {
    if (s.verified) delete s.verified;
    else s.verified = true;
    cleared = false;
    ctx.change();
  }
  function always() {
    asked = false;
    if (s.only_if) {
      delete s.only_if;
      edited("only_if");
    }
  }
  function speakers(next: string[]) {
    asked = true;
    setSpeakers(s, next);
    edited("only_if");
  }
  function stores(next: string[]) {
    asked = true;
    if (next.length > 0) (s.only_if ??= {}).stores = next;
    else {
      delete s.only_if?.stores;
      if (s.only_if && Object.keys(s.only_if).length === 0) delete s.only_if;
    }
    edited("only_if");
  }
  function undo() {
    revertAt(ctx.game, ctx.saved, path);
    ctx.change();
  }
</script>

<div class="detail" data-path={pathKey(path)}>
  <div class="top">
    <Field mark={mark("verified")} pkey={pathKey([...path, "verified"])}>
      <Switch checked={!!s.verified} title={s.verified ? t.checked : t.notChecked} help={s.verified ? t.checkedHelp : t.uncheckedHelp} onchange={verify} />
    </Field>
    <span class="space"></span>
    {#if unsaved}<button type="button" class="plain" title={t.undoHelp} onclick={undo}>{t.undo}</button>{/if}
    <button type="button" class="plain" aria-label={t.moveUp} title={t.moveUp} disabled={i === 0} onclick={() => onmove(-1)}>↑</button>
    <button type="button" class="plain" aria-label={t.moveDown} title={t.moveDown} disabled={i === count - 1} onclick={() => onmove(1)}>↓</button>
  </div>
  {#if cleared}<p class="note" role="status">{t.verifiedCleared}</p>{/if}

  <div class="block">
    <h4>{t.readHead}</h4>
    <SchemaField {ctx} schema={property(ctx.root, schema, "title")} name="title" path={[...path, "title"]} />
    <SchemaField {ctx} schema={property(ctx.root, schema, "reason")} name="reason" path={[...path, "reason"]} />
    <Optional shown={keeps(ctx, [...path, "follow_up"])} link={t.addFollowUp}>
      <SchemaField {ctx} schema={property(ctx.root, schema, "follow_up")} name="follow_up" path={[...path, "follow_up"]} />
    </Optional>
  </div>

  <div class="block" data-path={pathKey([...path, "only_if"])}>
    <h4>{t.whenHead}</h4>
    <div class="choices row" role="radiogroup" aria-label={t.whenHead}>
      <Choice on={!sometimes} title={t.always[0]} help={t.always[1]} onclick={always} />
      <Choice on={sometimes} title={t.sometimes[0]} help={t.sometimes[1]} onclick={() => (asked = true)} />
    </div>
    {#if sometimes}
      <div class="reveal">
        <Field label={t.labels["setting.only_if.speakers"]} help={String(property(ctx.root, schema, "only_if", "speakers").description ?? "")} mark={mark("only_if", "speakers")} pkey={pathKey([...path, "only_if", "speakers"])} error={ctx.errors[pathKey([...path, "only_if", "speakers"])]}>
          <Chips options={SPEAKERS} names={t.speakers} selected={speakersOf(s.only_if)} onchange={speakers} />
        </Field>
        {#if twoStores || s.only_if?.stores}
          <Field label={t.labels["setting.only_if.stores"]} mark={mark("only_if", "stores")} pkey={pathKey([...path, "only_if", "stores"])}>
            <Chips options={["steam", "gog"]} names={{ steam: "Steam", gog: "GOG" }} selected={s.only_if?.stores ?? []} onchange={stores} />
          </Field>
        {/if}
      </div>
    {/if}
  </div>

  <div class="block" data-path={pathKey([...path, "changes"])}>
    <h4>{t.editsHead}</h4>
    <Field mark={mark("changes")} error={ctx.errors[pathKey([...path, "changes"])]}>
      <div class="stack">
        <ChangesEditor changes={s.changes ?? {}} {files} onchange={(next) => { s.changes = next; edited("changes"); }} />
      </div>
    </Field>
  </div>

  <div class="actions">
    <button type="button" class="plain" onclick={ontransfer}>{kind === "audio_settings" ? t.moveToOptional : t.moveToAudio}</button>
    <button type="button" class="plain danger" onclick={ondelete}>{t.deleteSetting}</button>
  </div>
</div>

<style>
  .detail { display: grid; min-width: 0; }
  .top { display: flex; flex-wrap: wrap; gap: 12px; align-items: center; padding: 0 0 14px; border-bottom: 1px solid var(--line); }
  .space { flex: 1; }
  .block { display: grid; gap: 14px; padding: 18px 0; border-bottom: 1px solid var(--line); }
  h4 { font-size: 14px; font-weight: 600; }
  .actions { display: flex; flex-wrap: wrap; gap: 8px; justify-content: flex-end; padding: 16px 0; }
</style>
