<script lang="ts">
  import RatingSelect from "../ui/RatingSelect.svelte";
  import SchemaField from "./SchemaField.svelte";
  import Field from "./Field.svelte";
  import Chips from "./Chips.svelte";
  import ListField from "./ListField.svelte";
  import type { Schema } from "../../lib/api";
  import type { FormCtx } from "../../lib/form/ctx";
  import { ALSOFT_CHOICES, BASES, BASE_HELP, human } from "../../lib/form/labels";
  import { isUrl, joinLocation, rowFromSource, sourceFromRow, splitLocation } from "../../lib/form/rows";
  import { isUnsaved } from "../../lib/form/unsaved";
  import { getAt, pathKey, setAt, type Path } from "../../lib/form/paths";
  import { fieldKind, noneLabel, resolveRef } from "../../lib/form/schema";
  import { editorText as t } from "../../lib/strings";

  let { ctx, schema, name, path, label }: { ctx: FormCtx; schema: Schema; name: string; path: Path; label?: string } = $props();

  const s = $derived(resolveRef(ctx.root, schema));
  const kind = $derived(fieldKind(ctx.root, schema, name));
  const key = $derived(pathKey(path));
  const error = $derived(ctx.errors[key] ?? "");
  const unsaved = $derived(isUnsaved(ctx.game, ctx.saved, path));
  const lab = $derived(label ?? human(name));
  // A description written beside a $ref is about this field, so it wins over the shared definition's.
  const help = $derived((schema?.description as string | undefined) ?? (s.description as string | undefined) ?? "");
  const value = $derived(getAt(ctx.game, path));
  const text = $derived(typeof value === "string" ? value : "");
  const placeholder = $derived(
    name === "released" ? "YYYY-MM-DD" : name === "exe" ? "Game.exe" : name === "name" ? "Game name as the store lists it" : "",
  );

  function set(v: unknown) {
    setAt(ctx.game, path, v);
    ctx.change();
  }

  const options = $derived(((kind === "chips" ? resolveRef(ctx.root, s.items).enum : s.enum) ?? []) as string[]);
  const list = $derived(Array.isArray(value) ? (value as unknown[]) : []);
  const choices = $derived(path.includes("alsoft_ini") ? ALSOFT_CHOICES[name] : undefined);
  // A value that isn't one of the known choices stays selectable, so opening a profile never silently changes it.
  const choiceList = $derived(
    typeof value === "string" && value && !choices?.includes(value) ? [...(choices ?? []), value] : (choices ?? []),
  );
  const route = $derived(name === "locations" ? "locations" : name === "sources" ? "sources" : choices ? "choice" : kind);
  const selected = $derived(Array.isArray(value) ? (value as string[]) : []);
</script>

{#if route === "locations"}
  <Field pkey={key} {error} {unsaved} label={lab} {help} wide>
    <ListField items={list as string[]} blank="" addLabel={t.form.addLocation} reorder onchange={(next) => set(next)}>
      {#snippet row(item, update)}
        {@const split = splitLocation(item)}
        {@const loc = { ...split, base: split.base || BASES[0] }}
        <select value={loc.base} title={BASE_HELP[loc.base] ?? ""} onchange={(e) => update(joinLocation({ ...loc, base: e.currentTarget.value }))}>
          {#each BASES as b}<option value={b} title={BASE_HELP[b]}>{b}</option>{/each}
          {#if loc.base && !(BASES as readonly string[]).includes(loc.base)}<option value={loc.base}>{loc.base}</option>{/if}
        </select>
        <input type="text" placeholder={t.form.pathPlaceholder} value={loc.path} oninput={(e) => update(joinLocation({ ...loc, path: e.currentTarget.value }))} />
      {/snippet}
    </ListField>
  </Field>
{:else if route === "sources"}
  <Field pkey={key} {error} {unsaved} label={lab} {help} wide>
    <ListField items={list} blank="" addLabel={t.form.addSource} reorder onchange={(next) => set(next)}>
      {#snippet row(item, update)}
        {@const r = rowFromSource(item)}
        <input type="text" placeholder={t.form.sourceTitle} value={r.title} oninput={(e) => update(sourceFromRow({ ...r, title: e.currentTarget.value }))} />
        <input
          type="text"
          class:bad={r.url !== "" && !isUrl(r.url)}
          title={r.url !== "" && !isUrl(r.url) ? t.form.badUrl : ""}
          placeholder={t.form.sourceUrl}
          value={r.url}
          oninput={(e) => update(sourceFromRow({ ...r, url: e.currentTarget.value }))}
        />
      {/snippet}
    </ListField>
  </Field>
{:else if route === "choice"}
  <Field pkey={key} {error} {unsaved} label={lab} {help}>
    <select value={typeof value === "string" ? value : ""} onchange={(e) => set(e.currentTarget.value)}>
      <option value="">{noneLabel(path, s)}</option>
      {#each choiceList as o}<option value={o}>{o}</option>{/each}
    </select>
  </Field>
{:else if kind === "group"}
  <div class="group" class:unsaved data-path={key}>
    <div class="flabel">{lab}{#if help}<span class="qm" title={help}>?</span>{/if}</div>
    <div class="grid">
      {#each Object.entries(s.properties ?? {}) as [k, sub] (k)}
        {#if k !== "$schema"}
          <SchemaField {ctx} schema={sub as Schema} name={k} path={[...path, k]} />
        {/if}
      {/each}
    </div>
  </div>
{:else if kind === "enum" && name === "compatibility"}
  <Field pkey={key} {error} {unsaved} label={lab} {help}>
    <RatingSelect value={typeof value === "string" ? value : ""} none={noneLabel(path, s)} label={lab} onchange={set} />
  </Field>
{:else if kind === "enum"}
  <Field pkey={key} {error} {unsaved} label={lab} {help}>
    <select value={typeof value === "string" ? value : ""} onchange={(e) => set(e.currentTarget.value)}>
      <option value="">{noneLabel(path, s)}</option>
      {#each options as o}<option value={o}>{o}</option>{/each}
    </select>
  </Field>
{:else if kind === "boolean"}
  <Field pkey={key} {error} {unsaved} label={lab} {help}>
    <label class="switch">
      <input type="checkbox" checked={!!value} onchange={(e) => set(e.currentTarget.checked || undefined)} />
      <span class="muted">{value ? "Yes" : "No"}</span>
    </label>
  </Field>
{:else if kind === "integer"}
  <Field pkey={key} {error} {unsaved} label={lab} {help} req={name === "id"}>
    <input
      type="number"
      value={typeof value === "number" ? value : ""}
      onchange={(e) => set(e.currentTarget.value === "" ? undefined : parseInt(e.currentTarget.value, 10))}
    />
  </Field>
{:else if kind === "text" || kind === "long"}
  <Field pkey={key} {error} {unsaved} label={lab} {help} wide={kind === "long"} req={name === "name"}>
    {#if kind === "long"}
      <textarea maxlength={s.maxLength} value={text} oninput={(e) => set(e.currentTarget.value)}></textarea>
    {:else}
      <input type="text" maxlength={s.maxLength} {placeholder} value={text} oninput={(e) => set(e.currentTarget.value)} />
    {/if}
    {#snippet extra()}
      {#if s.maxLength}<span class="counter" class:over={text.length > s.maxLength - 5}>{text.length}/{s.maxLength}</span>{/if}
    {/snippet}
  </Field>
{:else if kind === "chips"}
  <Field pkey={key} {error} {unsaved} label={lab} {help}>
    <Chips {options} {selected} onchange={(next) => set(next)} />
  </Field>
{:else if kind === "list"}
  <Field pkey={key} {error} {unsaved} label={lab} {help} wide>
    <ListField items={list as string[]} blank="" addLabel={t.form.addItem} reorder onchange={(next) => set(next)}>
      {#snippet row(item, update)}
        <input type="text" value={item} oninput={(e) => update(e.currentTarget.value)} />
      {/snippet}
    </ListField>
  </Field>
{:else}
  <Field pkey={key} {error} {unsaved} label={lab} {help} wide>
    <span class="muted">{kind === "unsupported" ? t.form.unsupported : t.form.useJson}</span>
  </Field>
{/if}

<style>
  .group.unsaved { padding: 6px 8px; margin: -6px -8px; border-radius: 8px; background: var(--brass-bg); box-shadow: inset 0 0 0 1px var(--brass-line); }
</style>
