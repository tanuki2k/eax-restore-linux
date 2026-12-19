<script lang="ts">
  import { pcgwFind, openUrl, type PcgwFacts } from "../../lib/api";
  import { editorText } from "../../lib/strings";
  import type { FormCtx } from "../../lib/form/ctx";
  import { apply, pageTitle, rows, type Key } from "../../lib/form/pcgw";
  import Button from "../ui/Button.svelte";
  import Dialog from "../ui/Dialog.svelte";
  import TextLink from "../ui/TextLink.svelte";

  /** Fill from PCGamingWiki: looks the game's wiki page up and offers its date, description and store IDs in a pop-up. Nothing is written
   * until the ticked ones are applied. */
  let { ctx }: { ctx: FormCtx } = $props();
  const t = editorText.pcgw;

  let busy = $state(false);
  let error = $state<string | null>(null);
  let found = $state<{ facts: PcgwFacts; linked: boolean } | null>(null);
  let ticked: Record<string, boolean> = $state({});

  // The link only matters when the profile doesn't have it yet.
  const list = $derived(found ? rows(ctx.game, found.facts).filter((r) => r.key !== "source" || r.state === "new") : []);
  const anyNew = $derived(list.some((r) => r.state === "new"));

  async function look() {
    busy = true;
    error = null;
    try {
      const { title, linked } = pageTitle(ctx.game);
      const facts = await pcgwFind(String(ctx.game.name ?? ""), title);
      ticked = Object.fromEntries(rows(ctx.game, facts).map((r) => [r.key, r.tick]));
      found = { facts, linked };
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  function use() {
    if (!found) return;
    apply(ctx.game, found.facts, (Object.keys(ticked) as Key[]).filter((k) => ticked[k]));
    ctx.change();
    found = null;
  }
</script>

<div class="fill">
  <Button disabled={busy} onclick={look}>{busy ? t.looking : t.button}</Button>
  {#if error}<span class="error" role="alert">{error}</span>{/if}
</div>

{#if found}
  {@const f = found.facts}
  <Dialog title={t.title(String(ctx.game.name ?? f.title))} width={620} role="dialog" animate onclose={() => (found = null)}>
    {#if !found.linked}<p class="mute">{t.byName}</p>{/if}
    <table>
      <thead><tr><th></th><th>{t.now}</th><th>{t.wiki}</th></tr></thead>
      <tbody>
        {#each list as r (r.key)}
          <tr class:dim={r.state !== "new"}>
            <td>
              <label>
                <input type="checkbox" bind:checked={ticked[r.key]} disabled={r.state !== "new"} />
                {t[r.key]}
              </label>
            </td>
            <td class="v">{r.now || t.empty}</td>
            <td class="v">{#if r.state === "same"}{t.same}{:else if r.state === "none"}{t.none}{:else}{r.wiki}{/if}</td>
          </tr>
        {/each}
      </tbody>
    </table>
    {#if ticked.released}<p class="mute">{t.checkDate}</p>{/if}
    {#if f.eax != null}
      <p class="eax"><strong>{f.eax ? t.eaxYes : t.eaxNo}</strong>{#if f.eax_notes}{" "}{f.eax_notes}{/if}</p>
    {/if}
    {#if !anyNew}<p class="mute" role="status">{t.nothingNew}</p>{/if}
    <p class="mute"><TextLink onclick={() => openUrl(f.url).catch((e) => (error = String(e)))}>{t.open}</TextLink></p>
    {#snippet actions()}
      <Button kind="primary" disabled={!list.some((r) => ticked[r.key])} onclick={use}>{t.apply}</Button>
      <Button onclick={() => (found = null)}>{t.cancel}</Button>
    {/snippet}
  </Dialog>
{/if}

<style>
  .fill { display: flex; flex-wrap: wrap; gap: 8px 14px; align-items: center; }
  table { width: 100%; border-collapse: collapse; }
  th { padding: 0 12px 6px 0; white-space: nowrap; color: var(--mute); font-size: var(--fs-small); font-weight: 500; text-align: left; }
  td { padding: 8px 12px 8px 0; border-top: 1px solid var(--line); vertical-align: top; }
  td label { display: flex; gap: 8px; align-items: baseline; white-space: nowrap; }
  .v { overflow-wrap: anywhere; }
  tr.dim .v { color: var(--mute); }
  .eax { margin-top: 12px; }
  p { margin: 12px 0 0; }
</style>
