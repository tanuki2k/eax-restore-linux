<script lang="ts">
  import SchemaField from "./SchemaField.svelte";
  import Field from "./Field.svelte";
  import Chips from "./Chips.svelte";
  import type { Schema } from "../../lib/api";
  import type { FormCtx } from "../../lib/form/ctx";
  import { human } from "../../lib/form/labels";
  import { getAt, setAt, type Path } from "../../lib/form/paths";
  import { fieldKind, noneLabel, resolveRef } from "../../lib/form/schema";
  import { editorText as t } from "../../lib/strings";

  let { ctx, schema, name, path, label }: { ctx: FormCtx; schema: Schema; name: string; path: Path; label?: string } = $props();

  const s = $derived(resolveRef(ctx.root, schema));
  const kind = $derived(fieldKind(ctx.root, schema, name));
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
  const selected = $derived(Array.isArray(value) ? (value as string[]) : []);
</script>

{#if kind === "group"}
  <div class="group">
    <div class="flabel">{lab}{#if help}<span class="qm" title={help}>?</span>{/if}</div>
    <div class="grid">
      {#each Object.entries(s.properties ?? {}) as [k, sub] (k)}
        {#if k !== "$schema"}
          <SchemaField {ctx} schema={sub as Schema} name={k} path={[...path, k]} />
        {/if}
      {/each}
    </div>
  </div>
{:else if kind === "enum"}
  <Field label={lab} {help}>
    <select value={typeof value === "string" ? value : ""} onchange={(e) => set(e.currentTarget.value)}>
      <option value="">{noneLabel(path, s)}</option>
      {#each options as o}<option value={o}>{o}</option>{/each}
    </select>
  </Field>
{:else if kind === "boolean"}
  <Field label={lab} {help}>
    <label class="switch">
      <input type="checkbox" checked={!!value} onchange={(e) => set(e.currentTarget.checked || undefined)} />
      <span class="muted">{value ? "Yes" : "No"}</span>
    </label>
  </Field>
{:else if kind === "integer"}
  <Field label={lab} {help} req={name === "id"}>
    <input
      type="number"
      value={typeof value === "number" ? value : ""}
      onchange={(e) => set(e.currentTarget.value === "" ? undefined : parseInt(e.currentTarget.value, 10))}
    />
  </Field>
{:else if kind === "text" || kind === "long"}
  <Field label={lab} {help} wide={kind === "long"} req={name === "name"}>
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
  <Field label={lab} {help}>
    <Chips {options} {selected} onchange={(next) => set(next)} />
  </Field>
{:else}
  <Field label={lab} {help} wide>
    <span class="muted">{kind === "unsupported" ? t.form.unsupported : t.form.useJson}</span>
  </Field>
{/if}
