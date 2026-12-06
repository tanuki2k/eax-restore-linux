<script lang="ts">
  import { ed } from "../../lib/editorList.svelte";
  import { needsNotes, route, canTick, type SubmitCheck, type SubmitNeeds } from "../../lib/submit";
  import { submitText as t } from "../../lib/strings";
  import Card from "../ui/Card.svelte";
  import Cover from "../Cover.svelte";

  let {
    checks,
    ticked = $bindable(),
    needs,
    useBrowser = $bindable(),
  }: { checks: SubmitCheck[]; ticked: Record<string, boolean>; needs: SubmitNeeds | null; useBrowser: boolean } = $props();

  const notes = $derived(needs ? needsNotes(needs) : null);
  const art = (id: string) => ed.rows.find((r) => r.id === id && r.folder === "games")?.art ?? null;
</script>

<div class="two">
  <Card title={t.choose.heading}>
    <p class="help">{t.choose.help}</p>
    {#if checks.length === 0}
      <p class="help">{t.choose.none}</p>
    {/if}
    {#each checks as c (c.id)}
      <label class="pr" class:off={!canTick(c)}>
        <input type="checkbox" bind:checked={ticked[c.id]} disabled={!canTick(c)} />
        <span class="thumb"><Cover art={art(c.id)} name="" height="30px" /></span>
        <span class="name">{c.name}</span>
        <span class="state" class:bad={!canTick(c)}>{canTick(c) ? t.choose.changed : t.choose.problems(c.errors.length)}</span>
      </label>
    {/each}
    {#if checks.some((c) => !canTick(c))}<p class="help">{t.choose.cant}</p>{/if}
  </Card>

  <Card title={t.choose.before}>
    {#if notes}
      {#each notes.ok as line}<p class="line"><span class="ok" aria-hidden="true">✓</span>{line}</p>{/each}
      {#each notes.missing as line}<p class="line"><span class="warn" aria-hidden="true">!</span>{line}</p>{/each}
      {#if needs && (route(needs) === "gh" || useBrowser)}
        <button class="link" onclick={() => (useBrowser = !useBrowser)}>{useBrowser ? t.choose.usePulls : t.choose.useBrowser}</button>
      {/if}
    {:else}
      <p class="help">{t.choose.loading}</p>
    {/if}
  </Card>
</div>

<style>
  .two { display: grid; grid-template-columns: 1fr 340px; gap: 22px; align-items: start; }
  .help { margin: 0 0 10px; color: var(--mute); font-size: var(--fs-small); }
  .pr { display: grid; grid-template-columns: 18px 30px 1fr auto; gap: 12px; align-items: center; padding: 9px 0; border-top: 1px solid var(--line); cursor: pointer; }
  .pr.off { opacity: 0.55; cursor: default; }
  .thumb { width: 30px; height: 30px; overflow: hidden; border-radius: 5px; }
  .name { overflow: hidden; font-weight: 500; text-overflow: ellipsis; white-space: nowrap; }
  .state { padding: 2px 9px; border: 1px solid var(--blue-line); border-radius: 99px; color: var(--blue); font-size: 11.5px; white-space: nowrap; }
  .state.bad { border-color: var(--red-line); color: var(--red); }
  input[type="checkbox"] { accent-color: var(--brass); }
  .line { display: flex; gap: 10px; margin: 0; padding: 6px 0; font-size: 13px; }
  .ok { color: var(--teal); }
  .warn { color: var(--warn); }
  .link { margin-top: 8px; padding: 0; border: 0; background: none; color: var(--brass); font: inherit; font-size: var(--fs-small); text-decoration: underline; cursor: pointer; }
</style>
