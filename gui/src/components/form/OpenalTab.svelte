<script lang="ts">
  import Section from "./Section.svelte";
  import TweakList from "./TweakList.svelte";
  import Field from "./Field.svelte";
  import Switch from "./Switch.svelte";
  import Select from "../ui/Select.svelte";
  import type { FormCtx } from "../../lib/form/ctx";
  import { getAt, pathKey, setAt, type Path } from "../../lib/form/paths";
  import { isUnsaved, revertAt } from "../../lib/form/unsaved";
  import { ALSOFT, TWEAKS } from "../../lib/form/layout";
  import { ALSOFT_CHOICES } from "../../lib/form/labels";
  import { property } from "../../lib/form/schema";
  import { editorText } from "../../lib/strings";

  let { ctx }: { ctx: FormCtx } = $props();
  const t = editorText.form;
  const words = t.alsoft as Record<string, readonly [string, string]>;

  const anyValue = $derived(ALSOFT.some((a) => getAt(ctx.game, ["install", "alsoft_ini", a.group, a.key])));
  const verified = $derived(!!getAt(ctx.game, ["install", "alsoft_verified"]));
  let cleared = $state(false);

  // Changing a value means the old check no longer covers it.
  function set(path: Path, v: string) {
    setAt(ctx.game, path, v);
    if (getAt(ctx.game, ["install", "alsoft_verified"])) {
      setAt(ctx.game, ["install", "alsoft_verified"], undefined);
      cleared = true;
    }
    ctx.change();
  }
  function revert(path: Path) {
    revertAt(ctx.game, ctx.saved, path);
    ctx.change();
  }
  function check() {
    setAt(ctx.game, ["install", "alsoft_verified"], !verified || undefined);
    cleared = false;
    ctx.change();
  }
  const choices = (key: string, value: string) => {
    const known = ALSOFT_CHOICES[key] ?? [];
    return [{ id: "", text: t.alsoftDefault }, ...(value && !known.includes(value) ? [...known, value] : known).map((o) => ({ id: o, text: o }))];
  };
</script>

<Section title={t.parts.limits[0]} why={t.parts.limits[1]}>
  <TweakList {ctx} tweaks={TWEAKS.limits} />
</Section>

<Section title={t.parts.overrides[0]} why={t.parts.overrides[1]}>
  <div>
    {#each ALSOFT as a (a.key)}
      {@const path = ["install", "alsoft_ini", a.group, a.key]}
      {@const value = (getAt(ctx.game, path) as string | undefined) ?? ""}
      {@const unsaved = isUnsaved(ctx.game, ctx.saved, path)}
      <div class="line" data-path={pathKey(path)}>
        <div>
          <span class="lab">{words[a.key][0]}</span>
          <span class="qm" title={String(property(ctx.root, ctx.root, "install", "alsoft_ini", a.group, a.key).description ?? "")} role="img" aria-label={t.help}>?</span>
          <div class="hint">{words[a.key][1]}</div>
          {#if ctx.errors[pathKey(path)]}<div class="bad" role="alert">{ctx.errors[pathKey(path)]}</div>{/if}
        </div>
        <Field mark={unsaved ? "input" : "none"} undo={unsaved ? () => revert(path) : undefined}>
          <Select {value} label={words[a.key][0]} onchange={(v) => set(path, v)} choices={choices(a.key, value)} />
        </Field>
      </div>
    {/each}
  </div>
  <Field mark={isUnsaved(ctx.game, ctx.saved, ["install", "alsoft_verified"]) ? "box" : "none"} pkey={pathKey(["install", "alsoft_verified"])}>
    <Switch checked={anyValue && verified} disabled={!anyValue} title={t.checked} help={anyValue ? t.alsoftCheckedHelp : t.alsoftNone} onchange={check} />
  </Field>
  {#if cleared}<p class="note" role="status">{t.alsoftCleared}</p>{/if}
</Section>

<style>
  .line { display: grid; grid-template-columns: minmax(0, 1fr) 200px; gap: 16px; align-items: center; padding: 11px 0; border-bottom: 1px solid var(--line); }
  .line:first-child { padding-top: 0; }
  .lab { font-weight: 500; font-size: var(--fs-medium); margin-right: 6px; }
  .bad { color: var(--red); font-size: var(--fs-small); }
  .line :global(.rs) { width: 100%; }
  @container page (max-width: 640px) {
    .line { grid-template-columns: minmax(0, 1fr); gap: 8px; }
  }
</style>
