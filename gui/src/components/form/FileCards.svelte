<script lang="ts">
  import SchemaField from "./SchemaField.svelte";
  import Fold from "./Fold.svelte";
  import Field from "./Field.svelte";
  import Switch from "./Switch.svelte";
  import Button from "../ui/Button.svelte";
  import type { FormCtx } from "../../lib/form/ctx";
  import { getAt, pathKey, removeAt, setAt, type Path } from "../../lib/form/paths";
  import { isUnsaved } from "../../lib/form/unsaved";
  import { keeps } from "../../lib/form/visible";
  import { filesInUse, renameFile } from "../../lib/form/settings";
  import { property, resolveRef } from "../../lib/form/schema";
  import { editorText } from "../../lib/strings";

  let { ctx }: { ctx: FormCtx } = $props();
  const t = editorText.form;

  const files = $derived(((ctx.game.game_config as Record<string, unknown> | undefined)?.files ?? {}) as Record<string, { format?: string; locations?: string[]; all_locations?: boolean }>);
  const names = $derived(Object.keys(files));
  const schema = $derived(resolveRef(ctx.root, property(ctx.root, ctx.root, "game_config", "files").additionalProperties as never));

  let note = $state("");
  let adding = $state("");

  function rename(from: string, input: HTMLInputElement) {
    const result = renameFile(ctx.game, from, input.value);
    note = result === "exists" ? t.fileExists(input.value.trim()) : "";
    if (result !== "renamed") input.value = from;
    ctx.change();
  }

  // The format comes from the extension, as the profile editor did; it can be changed after.
  function add() {
    const n = adding.trim();
    if (!n) return;
    if (n in files) {
      note = t.fileExists(n);
      return;
    }
    const format = n.endsWith(".reg") ? "registry" : n.endsWith(".gdb") ? "binary_switches" : n.endsWith(".ltx") ? "key_value" : n.endsWith(".gas") ? "ini_braces" : "ini";
    setAt(ctx.game, ["game_config", "files", n], { format, locations: [n.endsWith(".reg") ? `prefix:${n}` : `game_exe:${n}`] }, { keep: true });
    adding = "";
    note = "";
    ctx.change();
  }

  function remove(n: string) {
    const gone = () => {
      removeAt(ctx.game, ["game_config", "files", n]);
      ctx.change();
    };
    const used = filesInUse(ctx.game, n);
    // Nothing uses it, so there's nothing to warn about.
    if (used === 0) gone();
    else ctx.ask({ message: t.removeFileAsk(n, used), ok: t.removeItem, onok: gone });
  }

  function everyCopy(path: Path) {
    setAt(ctx.game, path, !getAt(ctx.game, path) || undefined);
    ctx.change();
  }
</script>

<div class="files" data-path={JSON.stringify(["game_config", "files"])}>
  {#if names.length === 0}<p class="muted">{t.noFiles}</p>{/if}
  {#each names as name (name)}
    {@const base = ["game_config", "files", name] as Path}
    {@const rare = ["if_missing", "all_locations", "crash_marker"].some((k) => keeps(ctx, [...base, k]))}
    {@const second = (files[name].locations?.length ?? 0) > 1}
    <div class="card" data-path={pathKey(base)}>
      <header>
        <input class="filename" type="text" value={name} aria-label={t.fileNamePlaceholder} title={t.fileNameHelp} onchange={(e) => rename(name, e.currentTarget)} />
        <button type="button" class="plain danger" title={t.removeFile} onclick={() => remove(name)}>{t.removeItem}</button>
      </header>
      <SchemaField {ctx} schema={property(ctx.root, schema, "format")} name="format" path={[...base, "format"]} />
      <SchemaField {ctx} schema={property(ctx.root, schema, "locations")} name="locations" path={[...base, "locations"]} hint={files[name].format === "registry" ? t.registryPlace : t.filePlaces} />
      <Fold summary={rare ? t.foldMoreSet : t.foldMore} force={rare}>
        <SchemaField {ctx} schema={property(ctx.root, schema, "if_missing")} name="if_missing" path={[...base, "if_missing"]} />
        <Field mark={isUnsaved(ctx.game, ctx.saved, [...base, "all_locations"]) ? "box" : "none"} pkey={pathKey([...base, "all_locations"])}>
          <Switch checked={!!files[name].all_locations} disabled={!second && !files[name].all_locations} title={t.labels["files.all_locations"]} help={second ? t.allLocationsHelp : t.allLocationsNeeds} onchange={() => everyCopy([...base, "all_locations"])} />
        </Field>
        <SchemaField {ctx} schema={property(ctx.root, schema, "crash_marker")} name="crash_marker" path={[...base, "crash_marker"]} />
      </Fold>
    </div>
  {/each}
  <div class="addrow">
    <input type="text" placeholder={t.fileNamePlaceholder} bind:value={adding} onkeydown={(e) => e.key === "Enter" && add()} />
    <Button onclick={add}>{t.addFile}</Button>
  </div>
  {#if note}<p class="note" role="status">{note}</p>{/if}
</div>

<style>
  .files { display: grid; gap: 16px; max-width: 896px; padding: 18px 0; }
  .card { display: grid; gap: 16px; padding: 16px; border: 1px solid var(--line); border-radius: var(--r-card); }
  header { display: flex; gap: 8px; justify-content: space-between; align-items: center; }
  .filename { flex: 1; max-width: 320px; min-width: 0; font-family: var(--mono); }
  .addrow { display: flex; flex-wrap: wrap; gap: 8px; }
  .addrow input { flex: 1; min-width: 180px; max-width: 320px; }
</style>
