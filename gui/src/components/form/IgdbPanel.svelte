<script lang="ts">
  import { onMount } from "svelte";
  import { igdbFind, igdbStatus, openUrl, type IgdbFacts } from "../../lib/api";
  import { editorText } from "../../lib/strings";
  import type { FormCtx } from "../../lib/form/ctx";
  import Button from "../ui/Button.svelte";
  import Card from "../ui/Card.svelte";
  import TextLink from "../ui/TextLink.svelte";

  /** Fill from IGDB: a button that looks the game up and offers its description, release date and store IDs one by one. Nothing is written until the ticked ones are applied. */
  let { ctx }: { ctx: FormCtx } = $props();
  const t = editorText.igdb;

  type Store = { id?: number } | undefined;
  const stores = (): Record<string, Store> => (ctx.game.stores ?? {}) as Record<string, Store>;
  const now = (key: Key): string => {
    if (key === "description") return String(ctx.game.description ?? "");
    if (key === "released") return String(ctx.game.released ?? "");
    return String(stores()[key]?.id ?? "");
  };

  type Key = "description" | "released" | "steam" | "gog";
  const KEYS: Key[] = ["description", "released", "steam", "gog"];

  let ready = $state(false);
  let busy = $state(false);
  let error: string | null = $state(null);
  let note: string | null = $state(null);
  let found: IgdbFacts[] | null = $state(null);
  let chosen: IgdbFacts | null = $state(null);
  let ticked: Record<Key, boolean> = $state({ description: false, released: false, steam: false, gog: false });

  const suggestion = (f: IgdbFacts, key: Key): string => (f[key] == null ? "" : String(f[key]));
  /** What IGDB offers that the profile doesn't already say. */
  const offered = (f: IgdbFacts) => KEYS.filter((k) => suggestion(f, k) && suggestion(f, k) !== now(k));

  onMount(async () => {
    ready = (await igdbStatus().catch(() => null)) !== null;
  });

  function choose(f: IgdbFacts) {
    chosen = f;
    ticked = { description: false, released: false, steam: false, gog: false };
    for (const k of offered(f)) ticked[k] = true;
    if (!offered(f).length) note = t.nothingNew;
  }

  async function look() {
    busy = true;
    error = null;
    note = null;
    chosen = null;
    found = null;
    try {
      const steam = Number(stores().steam?.id) || null;
      const gog = Number(stores().gog?.id) || null;
      const list = await igdbFind(String(ctx.game.name ?? ""), steam, gog);
      if (!list.length) note = t.nothing;
      else if (list.length === 1) choose(list[0]);
      else found = list;
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  function apply() {
    const f = chosen;
    if (!f) return;
    const game = ctx.game as Record<string, any>;
    if (ticked.description && f.description) game.description = f.description;
    if (ticked.released && f.released) game.released = f.released;
    for (const k of ["steam", "gog"] as const) {
      if (!ticked[k] || f[k] == null) continue;
      game.stores ??= {};
      game.stores[k] ??= {};
      game.stores[k].id = f[k];
    }
    ctx.change();
    close();
  }

  function close() {
    chosen = null;
    found = null;
    note = null;
  }

  const open = $derived(!!chosen || !!found);
</script>

<div class="igdb">
  <Button disabled={busy || !ready} title={ready ? undefined : t.needsKey} onclick={look}>{busy ? t.looking : t.button}</Button>
  {#if !ready}<span class="mute">{t.needsKey}</span>{/if}
  {#if note && !open}<span class="mute" role="status">{note}</span>{/if}
  {#if error}<span class="error" role="alert">{error}</span>{/if}
</div>

{#if found}
  <Card>
    <h3>{t.pick}</h3>
    <ul class="picks">
      {#each found as f (f.id)}
        <li><button type="button" onclick={() => choose(f)}>{f.name}{#if f.released}<small>{f.released.slice(0, 4)}</small>{/if}</button></li>
      {/each}
    </ul>
    <div class="acts"><Button onclick={close}>{t.cancel}</Button></div>
  </Card>
{:else if chosen}
  {@const f = chosen}
  <Card>
    <h3>{t.from(f.name)}{#if f.url}{" "}<TextLink onclick={() => openUrl(f.url!).catch((e) => (error = String(e)))}>{t.open}</TextLink>{/if}</h3>
    {#if note}<p class="mute" role="status">{note}</p>{/if}
    <table>
      <thead><tr><th></th><th>{t.now}</th><th>{t.suggested}</th></tr></thead>
      <tbody>
        {#each KEYS as k (k)}
          {@const mine = suggestion(f, k)}
          <tr class:dim={!mine || mine === now(k)}>
            <td>
              <label>
                <input type="checkbox" bind:checked={ticked[k]} disabled={!mine || mine === now(k)} />
                {t[k]}
              </label>
            </td>
            <td class="v">{now(k) || t.empty}</td>
            <td class="v">{mine || t.empty}</td>
          </tr>
        {/each}
      </tbody>
    </table>
    {#if ticked.released}<p class="mute">{t.checkDate}</p>{/if}
    <div class="acts">
      <Button kind="primary" disabled={!KEYS.some((k) => ticked[k])} onclick={apply}>{t.apply}</Button>
      <Button onclick={close}>{t.cancel}</Button>
    </div>
  </Card>
{/if}

<style>
  .igdb { display: flex; flex-wrap: wrap; gap: 8px 14px; align-items: center; padding: 14px 0; border-bottom: 1px solid var(--line); }
  h3 { margin-bottom: 10px; font-size: var(--fs-head); font-weight: 600; }
  table { width: 100%; border-collapse: collapse; }
  th { padding: 0 0 6px; color: var(--mute); font-size: var(--fs-small); font-weight: 500; text-align: left; }
  td { padding: 8px 12px 8px 0; border-top: 1px solid var(--line); vertical-align: top; }
  td label { display: flex; gap: 8px; align-items: baseline; white-space: nowrap; }
  .v { overflow-wrap: anywhere; }
  tr.dim .v { color: var(--mute); }
  .picks { display: grid; gap: 6px; margin: 0 0 12px; padding: 0; list-style: none; }
  .picks button { display: flex; gap: 10px; align-items: baseline; width: 100%; padding: 8px 12px; border: 1px solid var(--line); border-radius: var(--r-btn); background: none; color: var(--text); text-align: left; cursor: pointer; }
  .picks button:hover { background: var(--panel2); }
  small { color: var(--mute); }
  .acts { display: flex; gap: 8px; margin-top: 14px; }
</style>
