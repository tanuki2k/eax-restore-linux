<script lang="ts">
  import SchemaField from "./SchemaField.svelte";
  import Confirm from "../Confirm.svelte";
  import type { Schema } from "../../lib/api";
  import type { FormCtx } from "../../lib/form/ctx";
  import { removeAt, setAt } from "../../lib/form/paths";
  import { resolveRef } from "../../lib/form/schema";
  import { filesInUse, renameFile } from "../../lib/form/settings";
  import { editorText } from "../../lib/strings";

  let { ctx }: { ctx: FormCtx } = $props();
  const t = editorText.form;

  const files = $derived(((ctx.game.game_config as Record<string, unknown> | undefined)?.files ?? {}) as Record<string, unknown>);
  const names = $derived(Object.keys(files));
  const fileSchema = $derived(
    resolveRef(ctx.root, resolveRef(ctx.root, resolveRef(ctx.root, ctx.root.properties?.game_config).properties?.files).additionalProperties),
  );

  let note = $state("");
  let adding = $state("");
  let removing: string | null = $state(null);

  function rename(from: string, input: HTMLInputElement) {
    const result = renameFile(ctx.game, from, input.value);
    if (result === "exists") note = t.fileExists(input.value.trim());
    else note = "";
    if (result !== "renamed") input.value = from;
    ctx.change();
  }

  // The format comes from the extension, as the profile editor did; the player can change it after.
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

  function remove() {
    if (removing) removeAt(ctx.game, ["game_config", "files", removing]);
    removing = null;
    ctx.change();
  }
  function ask(n: string) {
    removing = n;
    // Nothing uses it, so there's nothing to warn about.
    if (filesInUse(ctx.game, n) === 0) remove();
  }
</script>

<div class="files">
  {#if names.length === 0}<p class="muted">{t.noFiles}</p>{/if}
  {#each names as name (name)}
    <div class="card" data-path={JSON.stringify(["game_config", "files", name])}>
      <header>
        <input class="filename" value={name} aria-label={t.fileNamePlaceholder} title={t.fileNameHelp} onchange={(e) => rename(name, e.currentTarget)} />
        <button class="icon" title={t.removeFile} aria-label={`${t.removeFile}: ${name}`} onclick={() => ask(name)}>✕</button>
      </header>
      <div class="grid">
        {#each Object.entries(fileSchema.properties ?? {}) as [k, sub] (k)}
          <SchemaField {ctx} schema={sub as Schema} name={k} path={["game_config", "files", name, k]} />
        {/each}
      </div>
    </div>
  {/each}
  <div class="addrow">
    <input type="text" placeholder={t.fileNamePlaceholder} bind:value={adding} onkeydown={(e) => e.key === "Enter" && add()} />
    <button onclick={add}>+ {t.addFile}</button>
  </div>
  {#if note}<p class="note" role="status">{note}</p>{/if}
</div>

{#if removing && filesInUse(ctx.game, removing) > 0}
  <Confirm message={t.removeFileAsk(removing, filesInUse(ctx.game, removing))} ok={t.removeItem} cancel={t.keep} danger onok={remove} oncancel={() => (removing = null)} />
{/if}

<style>
  .files { display: grid; gap: 10px; }
  .card { border: 1px solid var(--line); border-radius: 9px; padding: 10px 12px; display: grid; gap: 8px; }
  header { display: flex; gap: 8px; }
  .filename { flex: 1; font-family: var(--mono); }
  input, button { padding: 6px 10px; border: 1px solid var(--line); border-radius: 8px; background: var(--panel); color: var(--text); font: inherit; }
  button { background: var(--panel2); cursor: pointer; }
  .addrow { display: flex; gap: 8px; }
  .addrow input { flex: 1; }
  .note { margin: 0; color: var(--brass); font-size: 12.5px; }
  .muted { color: var(--mute); margin: 0; }
</style>
