<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import Select from "../ui/Select.svelte";
  import Button from "../ui/Button.svelte";
  import RatingSelect from "../ui/RatingSelect.svelte";
  import Field from "./Field.svelte";
  import Chips from "./Chips.svelte";
  import ListField from "./ListField.svelte";
  import StepsField from "./StepsField.svelte";
  import Switch from "./Switch.svelte";
  import { markerPaths, type Schema } from "../../lib/api";
  import type { FormCtx } from "../../lib/form/ctx";
  import { ALSOFT_CHOICES, BASES, BASE_HELP, human } from "../../lib/form/labels";
  import { fileName, idValue, isUrl, joinLocation, patchFromRow, rowFromPatch, rowFromSource, sourceFromRow, splitLocation } from "../../lib/form/rows";
  import { isUnsaved, revertAt } from "../../lib/form/unsaved";
  import { getAt, pathKey, setAt, stableJson, type Path } from "../../lib/form/paths";
  import { fieldKind, noneLabel, resolveRef } from "../../lib/form/schema";
  import { fieldId } from "../../lib/form/ids";
  import { editorText } from "../../lib/strings";

  let {
    ctx,
    schema,
    name,
    path,
    label,
    hint,
    bare = false,
  }: { ctx: FormCtx; schema: Schema; name: string; path: Path; label?: string; hint?: string; bare?: boolean } = $props();
  const t = editorText.form;

  const s = $derived(resolveRef(ctx.root, schema));
  const kind = $derived(fieldKind(ctx.root, schema, name));
  const key = $derived(pathKey(path));
  const id = $derived(fieldId(path));
  const error = $derived(ctx.errors[key] ?? "");
  const unsaved = $derived(isUnsaved(ctx.game, ctx.saved, path));
  const lab = $derived.by(() => {
    if (label !== undefined) return label;
    const l = (t.labels as Record<string, string | ((store: string) => string)>)[id];
    return typeof l === "string" ? l : human(name);
  });
  const line = $derived(hint ?? (t.hints as Record<string, string>)[id] ?? "");
  // A description written beside a $ref is about this field, so it wins over the shared definition's.
  const help = $derived((schema?.description as string | undefined) ?? (s.description as string | undefined) ?? "");
  const value = $derived(getAt(ctx.game, path));
  const text = $derived(typeof value === "string" ? value : "");
  const placeholder = $derived(name === "released" ? "YYYY-MM-DD" : name === "exe" ? "Game.exe" : "");

  function set(v: unknown) {
    setAt(ctx.game, path, v);
    ctx.change();
  }
  async function browse() {
    // Both capitalisations: the picker's filter on Linux can be case-sensitive.
    const picked = await open({ multiple: false, title: t.pickExe(typeof ctx.game.name === "string" ? ctx.game.name : ""), filters: [{ name: t.programFiles, extensions: ["exe", "EXE"] }] });
    if (typeof picked === "string") set(fileName(picked));
  }
  // The files are measured from the folder that holds the exe, and the ones already listed stay.
  let pickError = $state("");
  async function browseMarkers() {
    pickError = "";
    const picked = await open({ multiple: true, title: t.pickMarkers(typeof ctx.game.name === "string" ? ctx.game.name : "") });
    const files = typeof picked === "string" ? [picked] : (picked ?? []);
    if (files.length === 0) return;
    try {
      const paths = await markerPaths(files, typeof ctx.game.exe === "string" ? ctx.game.exe : "");
      set([...new Set([...(list as string[]).filter((x) => x !== ""), ...paths])]);
    } catch (e) {
      pickError = String(e);
    }
  }
  const revert = () => {
    revertAt(ctx.game, ctx.saved, path);
    ctx.change();
  };

  // Rollback steps are one string in the file, a row an action here.
  const isSteps = $derived(name === "rollback_steps" || path.includes("rollback_steps_by_launcher"));
  const options = $derived(((kind === "chips" ? resolveRef(ctx.root, s.items).enum : s.enum) ?? []) as string[]);
  const list = $derived(Array.isArray(value) ? (value as unknown[]) : []);
  const wasList = $derived.by(() => {
    const was = getAt(ctx.saved, path);
    return Array.isArray(was) ? (was as unknown[]) : [];
  });
  const differs = (i: number) => stableJson(list[i]) !== stableJson(wasList[i]);
  const alsoft = $derived(path.includes("alsoft_ini") ? ALSOFT_CHOICES[name] : undefined);
  // A value that isn't one of the known choices stays selectable, so opening a profile never silently changes it.
  const withCurrent = (known: string[]) => (typeof value === "string" && value && !known.includes(value) ? [...known, value] : known);
  const names = $derived((t.choices as Record<string, Record<string, string>>)[id] ?? {});
  const route = $derived(name === "locations" ? "locations" : name === "sources" ? "sources" : name === "patches" ? "patches" : name === "official_patches" ? "official" : isSteps ? "steps" : alsoft ? "choice" : kind);

  const isList = $derived(route === "steps" || route === "locations" || route === "sources" || route === "patches" || route === "official" || route === "list");
  const isControl = $derived(["choice", "enum", "integer", "text", "long"].includes(route));
  // In a list only the rows that differ light up; a control carries its own mark; the rest get the box.
  const mark = $derived(!unsaved ? "none" : ctx.boxed ? "box" : isList ? "none" : isControl ? "input" : "box");
  const rowClass = (i: number) => !ctx.boxed && differs(i);
  const registry = $derived(name === "locations" && getAt(ctx.game, [...path.slice(0, -1), "format"]) === "registry");
  const bases = $derived(BASES.filter((b) => (b === "prefix") === registry));
</script>

<Field
  pkey={key}
  {error}
  {mark}
  undo={unsaved ? revert : undefined}
  label={bare || kind === "boolean" ? "" : lab}
  {help}
  hint={kind === "boolean" ? "" : line}
  wide={kind === "long" || isList}
  req={name === "name" || name === "id"}
>
  {#if route === "locations"}
    <ListField items={list as string[]} blank="" addLabel={t.addLocation} reorder onchange={(next) => set(next)}>
      {#snippet row(item, update, i)}
        {@const split = splitLocation(item)}
        {@const loc = { ...split, base: split.base || bases[0] }}
        <Select
          value={loc.base}
          title={BASE_HELP[loc.base] ?? ""}
          label={lab}
          onchange={(v) => update(joinLocation({ ...loc, base: v }))}
          choices={[...bases.map((b) => ({ id: b, text: b, title: BASE_HELP[b] })), ...(loc.base && !(bases as string[]).includes(loc.base) ? [{ id: loc.base, text: loc.base }] : [])]}
        />
        <input type="text" class:changed={rowClass(i)} placeholder={t.pathPlaceholder} value={loc.path} oninput={(e) => update(joinLocation({ ...loc, path: e.currentTarget.value }))} />
      {/snippet}
    </ListField>
  {:else if route === "sources"}
    <ListField items={list} blank="" addLabel={t.addSource} reorder onchange={(next) => set(next)}>
      {#snippet row(item, update, i)}
        {@const r = rowFromSource(item)}
        <input type="text" class:changed={rowClass(i)} placeholder={t.sourceTitle} value={r.title} oninput={(e) => update(sourceFromRow({ ...r, title: e.currentTarget.value }))} />
        <input
          type="text"
          class:changed={rowClass(i)}
          class:bad={r.url !== "" && !isUrl(r.url)}
          title={r.url !== "" && !isUrl(r.url) ? t.badUrl : ""}
          placeholder={t.sourceUrl}
          value={r.url}
          oninput={(e) => update(sourceFromRow({ ...r, url: e.currentTarget.value }))}
        />
      {/snippet}
    </ListField>
  {:else if route === "patches"}
    <ListField items={list} blank={{ title: "", url: "" }} addLabel={t.addPatch} reorder onchange={(next) => set(next)}>
      {#snippet row(item, update, i)}
        {@const r = rowFromPatch(item)}
        <div class="patch">
          <input type="text" class:changed={rowClass(i)} aria-label={t.patchTitle} placeholder={t.patchTitle} value={r.title} oninput={(e) => update(patchFromRow({ ...r, title: e.currentTarget.value }))} />
          <input
            type="text"
            class:changed={rowClass(i)}
            class:bad={r.url !== "" && !isUrl(r.url)}
            title={r.url !== "" && !isUrl(r.url) ? t.badUrl : ""}
            aria-label={t.patchUrl}
            placeholder={t.sourceUrl}
            value={r.url}
            oninput={(e) => update(patchFromRow({ ...r, url: e.currentTarget.value }))}
          />
          <textarea class:changed={rowClass(i)} rows="2" maxlength="300" aria-label={t.patchDescription} placeholder={t.patchDescription} value={r.description} oninput={(e) => update(patchFromRow({ ...r, description: e.currentTarget.value }))}></textarea>
        </div>
      {/snippet}
    </ListField>
  {:else if route === "official"}
    <ListField items={list} blank={{ title: "", version: "", url: "" }} addLabel={t.addOfficialPatch} reorder onchange={(next) => set(next)}>
      {#snippet row(item, update, i)}
        {@const r = { title: "", version: "", url: "", ...(item as Record<string, string>) }}
        <div class="patch official">
          <input type="text" class:changed={rowClass(i)} maxlength="80" aria-label={t.patchTitle} placeholder={t.patchTitle} value={r.title} oninput={(e) => update({ ...r, title: e.currentTarget.value })} />
          <input type="text" class:changed={rowClass(i)} maxlength="40" aria-label={t.patchVersion} placeholder={t.patchVersion} value={r.version} oninput={(e) => update({ ...r, version: e.currentTarget.value })} />
          <input
            type="text"
            class:changed={rowClass(i)}
            class:bad={r.url !== "" && !isUrl(r.url)}
            title={r.url !== "" && !isUrl(r.url) ? t.badUrl : ""}
            aria-label={t.patchUrl}
            placeholder={t.sourceUrl}
            value={r.url}
            oninput={(e) => update({ ...r, url: e.currentTarget.value })}
          />
        </div>
      {/snippet}
    </ListField>
  {:else if route === "list"}
    <ListField items={list} blank={""} addLabel={t.addItem} reorder onchange={(next) => set(next)}>
      {#snippet row(item, update, i)}
        <!-- Steam's app IDs are numbers in the file, so they stay numbers here. -->
        {@const numeric = resolveRef(ctx.root, s.items).type === "integer"}
        <input type="text" class:changed={rowClass(i)} value={String(item)} oninput={(e) => update(numeric && /^\d+$/.test(e.currentTarget.value) ? Number(e.currentTarget.value) : e.currentTarget.value)} />
      {/snippet}
    </ListField>
    {#if name === "marker_files"}
      <div class="pick"><Button onclick={browseMarkers}>{t.browse}</Button>{#if pickError}<span class="bad" role="alert">{pickError}</span>{/if}</div>
    {/if}
  {:else if route === "steps"}
    <StepsField value={text} label={lab} onchange={set} />
  {:else if route === "choice"}
    <Select value={text} label={lab} onchange={set} choices={[{ id: "", text: t.alsoftDefault }, ...withCurrent(alsoft ?? []).map((o) => ({ id: o, text: o }))]} />
  {:else if kind === "enum" && name === "compatibility"}
    <RatingSelect value={text} none={noneLabel(path, s)} label={lab} onchange={set} />
  {:else if kind === "enum"}
    <Select value={text} label={lab} onchange={set} choices={[{ id: "", text: names[""] ?? noneLabel(path, s) }, ...withCurrent(options).map((o) => ({ id: o, text: names[o] ?? o }))]} />
  {:else if kind === "boolean"}
    <Switch checked={!!value} title={lab} help={line} onchange={() => set(!value || undefined)} />
  {:else if kind === "integer"}
    <input type="text" inputmode="numeric" class="short" aria-label={lab} value={value ?? ""} onchange={(e) => set(idValue(e.currentTarget.value))} />
  {:else if kind === "long"}
    <textarea maxlength={s.maxLength} aria-label={lab} value={text} oninput={(e) => set(e.currentTarget.value)}></textarea>
  {:else if kind === "text"}
    <input type="text" maxlength={s.maxLength} aria-label={lab} {placeholder} value={text} oninput={(e) => set(e.currentTarget.value)} />
    {#if name === "exe"}<Button onclick={browse}>{t.browse}</Button>{/if}
  {:else if kind === "chips"}
    <Chips {options} selected={list as string[]} onchange={(next) => set(next)} />
  {:else}
    <span class="muted">{kind === "unsupported" ? t.unsupported : t.useJson}</span>
  {/if}
  {#snippet extra()}
    {#if (kind === "text" || kind === "long") && s.maxLength}<span class="counter" class:over={text.length > s.maxLength - 5}>{text.length}/{s.maxLength}</span>{/if}
  {/snippet}
</Field>

<style>
  .pick { display: flex; gap: 10px; align-items: center; margin-top: 8px; }
  .pick .bad { color: var(--red); font-size: var(--fs-small); }
  /* A patch is a name and an address side by side, with what it does under both. */
  .patch { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1.5fr); gap: 6px; width: 100%; }
  .patch textarea { grid-column: 1 / -1; }
  .patch.official { grid-template-columns: minmax(0, 1.2fr) minmax(0, 0.6fr) minmax(0, 1.5fr); }
  .patch input.bad { border-color: var(--red); }
  @container page (max-width: 640px) {
    .patch, .patch.official { grid-template-columns: minmax(0, 1fr); }
  }
</style>
