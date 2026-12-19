<script lang="ts">
  import Section from "./Section.svelte";
  import SchemaField from "./SchemaField.svelte";
  import SubTabs from "./SubTabs.svelte";
  import type { FormCtx } from "../../lib/form/ctx";
  import { removeAt, setAt } from "../../lib/form/paths";
  import { property, resolveRef } from "../../lib/form/schema";
  import { isUnsaved } from "../../lib/form/unsaved";
  import { editorText } from "../../lib/strings";

  type Pick = "game" | "steam" | "gog" | "non_store";
  let { ctx }: { ctx: FormCtx } = $props();
  const t = editorText.form;
  const stores = ["steam", "gog", "non_store"] as const;
  const names = { steam: "Steam", gog: "GOG", non_store: "Non-store copy" };

  const field = (k: string) => property(ctx.root, ctx.root, k);
  const storeField = $derived(property(ctx.root, resolveRef(ctx.root, property(ctx.root, ctx.root, "stores", "steam")), "patches"));
  // A store's own list, even an empty one, replaces the game's; no list at all takes the game's.
  const hasOwn = (k: (typeof stores)[number]) => Array.isArray(listed[k]?.patches);
  const listed = $derived((ctx.game.stores ?? {}) as Record<string, Record<string, unknown> | undefined>);
  const sold = $derived(stores.filter((k) => listed[k]));
  const gameList = $derived((ctx.game.patches as { title?: string }[] | undefined) ?? []);
  const ownList = (k: (typeof stores)[number]) => (listed[k]?.patches as unknown[] | undefined) ?? [];
  const problem = (prefix: string) => Object.keys(ctx.errors).some((e) => e.startsWith(prefix));

  let pick: Pick = $state("game");
  // A problem on a store's list opens that store's list; one on the game's opens Every copy.
  $effect(() => {
    const r = ctx.reveal;
    if (r?.[0] === "patches") pick = "game";
    else if (r?.[0] === "stores" && r[2] === "patches" && (r[1] === "steam" || r[1] === "gog" || r[1] === "non_store")) pick = r[1];
  });
  // A store with no list of its own is shown plain until someone wants it to differ.
  let wanted: Record<string, boolean> = $state({});
  const own = (k: (typeof stores)[number]) => hasOwn(k) || !!wanted[k];
  function none(k: (typeof stores)[number]) {
    setAt(ctx.game, ["stores", k, "patches"], [], { keep: true });
    wanted[k] = true;
    ctx.change();
  }
  function same(k: (typeof stores)[number]) {
    removeAt(ctx.game, ["stores", k, "patches"]);
    wanted[k] = false;
    ctx.change();
  }
  // A store the profile no longer lists can't stay picked.
  const shown = $derived(pick === "game" || sold.includes(pick) ? pick : "game");
</script>

{#if sold.length > 0}
  <SubTabs
    value={shown}
    onchange={(id) => (pick = id as Pick)}
    options={[
      {
        id: "game",
        label: t.patchesAll,
        count: gameList.length,
        edited: isUnsaved(ctx.game, ctx.saved, ["patches"]),
        problem: problem('["patches"'),
      },
      ...sold.map((k) => ({
        id: k,
        label: names[k],
        count: hasOwn(k) ? ownList(k).length : undefined,
        note: own(k) ? undefined : t.patchesSameNote,
        edited: isUnsaved(ctx.game, ctx.saved, ["stores", k, "patches"]),
        problem: problem(`["stores","${k}","patches"`),
      })),
    ]}
  />
{/if}

{#if shown === "game"}
  <Section title={t.parts.patches[0]} why={t.parts.patches[1]}>
    <SchemaField {ctx} schema={field("patches")} name="patches" path={["patches"]} bare />
  </Section>
{:else}
  {#key shown}
    <Section title={t.parts.patchesStore[0](names[shown])} why={t.parts.patchesStore[1](names[shown])}>
      {#if own(shown)}
        <div class="reveal">
          {#if hasOwn(shown) && ownList(shown).length === 0 && gameList.length > 0}<p class="muted">{t.patchesNoneNote(names[shown])}</p>{/if}
          <SchemaField {ctx} schema={storeField} name="patches" path={["stores", shown, "patches"]} bare />
          <button type="button" class="addlink" onclick={() => same(shown)}>{t.useSamePatches}</button>
        </div>
      {:else}
        <div class="inherit">
          <span>{t.parts.patches[0]}</span>
          <span class="muted">{t.sameAsAll(gameList.map((p) => p.title).filter(Boolean).join(", ") || t.noPatches)}</span>
          <button type="button" class="plain" onclick={() => (wanted[shown] = true)}>{t.changeFor(names[shown])}</button>
          {#if gameList.length > 0}<button type="button" class="plain" onclick={() => none(shown)}>{t.showNone(names[shown])}</button>{/if}
        </div>
      {/if}
    </Section>
  {/key}
{/if}

<style>
  .inherit { display: grid; grid-template-columns: 110px minmax(0, 1fr) auto; gap: 12px; align-items: center; }
  @container page (max-width: 640px) {
    .inherit { grid-template-columns: minmax(0, 1fr) auto; row-gap: 2px; }
    .inherit .muted { grid-column: 1; grid-row: 2; }
    .inherit button { grid-column: 2; grid-row: 1 / span 2; }
  }
</style>
