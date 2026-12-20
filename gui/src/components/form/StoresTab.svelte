<script lang="ts">
  import Section from "./Section.svelte";
  import SchemaField from "./SchemaField.svelte";
  import SubTabs from "./SubTabs.svelte";
  import Fold from "./Fold.svelte";
  import Optional from "./Optional.svelte";
  import Button from "../ui/Button.svelte";
  import type { Schema } from "../../lib/api";
  import type { FormCtx } from "../../lib/form/ctx";
  import { removeAt, setAt, type Path } from "../../lib/form/paths";
  import { keeps } from "../../lib/form/visible";
  import { isUnsaved } from "../../lib/form/unsaved";
  import { LAUNCHERS, ratingOf, storeFields, type Store, type StoreTab } from "../../lib/form/layout";
  import { property, resolveRef } from "../../lib/form/schema";
  import { editorText } from "../../lib/strings";

  let { ctx, store: tab = $bindable() }: { ctx: FormCtx; store: StoreTab } = $props();
  const store = $derived(tab as Store);
  const nonStore = $derived(tab === "non_store");
  const t = editorText.form;
  const stores = ["steam", "gog", "non_store"] as const;
  const names = { steam: "Steam", gog: "GOG", non_store: "Non-store copy" };
  const launcherNames = { heroic: "Heroic", irori: "Irori", faugus: "Faugus", lutris: "Lutris", bottles: "Bottles" };

  const listed = $derived((ctx.game.stores ?? {}) as Record<string, Record<string, unknown> | undefined>);
  const block = $derived(listed[store]);
  const storeSchema = $derived(resolveRef(ctx.root, property(ctx.root, ctx.root, "stores", store)));
  const field = (k: string) => property(ctx.root, storeSchema, k) as Schema;
  const at = (k: string): Path => ["stores", store, k];
  const has = (k: string) => storeFields(store).includes(k);
  const seen = (...ks: string[]) => ks.some((k) => has(k) && keeps(ctx, at(k)));

  // A problem on a store's field switches to that store.
  $effect(() => {
    const r = ctx.reveal;
    if (r?.[0] === "stores" && (r[1] === "steam" || r[1] === "gog" || r[1] === "non_store")) tab = r[1];
    if (r?.[0] === "marker_files") tab = "non_store";
  });

  // The store's own API or rating is asked for only once someone wants it to differ.
  let wanted: Record<string, boolean> = $state({});
  const own = (k: string) => seen(k) || !!wanted[`${store}.${k}`];
  function same(k: string) {
    removeAt(ctx.game, at(k));
    wanted[`${store}.${k}`] = false;
    ctx.change();
  }
  const inherited = (k: string): string => {
    if (k === "api") {
      const api = (ctx.game.eax as { api?: "directsound3d" | "openal" } | undefined)?.api;
      return api ? t.choices["eax.api"][api] : t.notSet;
    }
    const r = (ctx.game.compatibility as keyof typeof t.ratings | undefined) ?? "";
    return t.ratings[r]?.[0] ?? String(r);
  };

  function add() {
    setAt(ctx.game, ["stores", store], {}, { keep: true });
    ctx.change();
  }
  function remove() {
    const gone = store;
    ctx.ask({
      message: t.removeStoreAsk(names[gone]),
      ok: t.remove,
      onok: () => {
        removeAt(ctx.game, ["stores", gone]);
        ctx.change();
      },
    });
  }
</script>

<div data-path={JSON.stringify(["stores"])}>
  <div class="pick">
  <SubTabs
    value={tab}
    onchange={(id) => (tab = id as StoreTab)}
    options={[
      ...stores.map((k) => ({
        id: k as StoreTab,
        label: names[k],
        note: listed[k] ? undefined : t.notSold,
        edited: isUnsaved(ctx.game, ctx.saved, ["stores", k]) || (k === "non_store" && isUnsaved(ctx.game, ctx.saved, ["marker_files"])),
        problem: Object.keys(ctx.errors).some((e) => e.startsWith(`["stores","${k}"`) || (k === "non_store" && e.startsWith('["marker_files"'))),
      })),
    ]}
  />
  {#if block}<button type="button" class="plain danger" onclick={remove}>{t.removeStore(names[store])}</button>{/if}
  </div>

  {#if !block}
    {#if Object.keys(listed).length === 0}<p class="note" role="status">{t.needStore}</p>{/if}
    <div class="empty">
      <span>{t.noStore(names[store])}</span>
      <Button onclick={add}>{t.addStore(names[store])}</Button>
    </div>
  {:else}
    {#key store}
      {#if nonStore}
        <Section title={t.parts.nonStore[0]} why={t.parts.nonStore[1]}>
          <SchemaField {ctx} schema={property(ctx.root, ctx.root, "marker_files")} name="marker_files" path={["marker_files"]} />
          <SchemaField {ctx} schema={field("store_details")} name="store_details" path={at("store_details")} />
        </Section>
      {:else}
        <Section title={t.parts.listing[0]} why={t.parts.listing[1](names[store])}>
          <SchemaField {ctx} schema={field("id")} name="id" path={at("id")} label={t.labels["stores.id"](names[store])} hint={t.storeIdHint[store as "steam" | "gog"]} />
          <SchemaField {ctx} schema={field("delisted")} name="delisted" path={at("delisted")} />
          <SchemaField {ctx} schema={field("store_details")} name="store_details" path={at("store_details")} />
        </Section>
      {/if}

      <Section title={t.parts.differences[0]} why={t.parts.differences[1](names[store])}>
        {#each ["api", "compatibility"] as k (k)}
          {#if own(k)}
            <div class="reveal">
              <SchemaField {ctx} schema={field(k)} name={k} path={at(k)} />
              <button type="button" class="addlink" onclick={() => same(k)}>{t.useSame}</button>
            </div>
          {:else}
            <div class="inherit">
              <span>{k === "api" ? t.labels["stores.api"] : t.labels["stores.compatibility"]}</span>
              <span class="muted">{t.sameAsEax(inherited(k))}</span>
              <button type="button" class="plain" onclick={() => (wanted[`${store}.${k}`] = true)}>{t.changeFor(names[store])}</button>
            </div>
          {/if}
        {/each}
        {#if ["playable", "unsupported"].includes(ratingOf(ctx.game, store)) || seen("problem")}
          <Optional shown={seen("problem")} link={t.addStoreProblem(names[store])}>
            <SchemaField {ctx} schema={field("problem")} name="problem" path={at("problem")} label={t.labels["stores.problem"](names[store])} />
          </Optional>
        {/if}
      </Section>

      {#if nonStore}
        <Section title={t.parts.officialPatches[0]} why={t.parts.officialPatches[1]}>
          <SchemaField {ctx} schema={field("official_patches")} name="official_patches" path={at("official_patches")} bare />
        </Section>
      {:else}
        <Section title={t.parts.rollback[0]} why={t.parts.rollback[1]}>
          {@const set = seen("beta_branch", "rollback_version", "rollback_steps", "rollback_steps_by_launcher", "rollback_builds")}
          <Fold summary={set ? t.foldSet : t.foldNothing} force={set}>
            {#each ["beta_branch", "rollback_version", "rollback_steps", "rollback_builds"].filter(has) as k (k)}
              <SchemaField {ctx} schema={field(k)} name={k} path={at(k)} />
            {/each}
            {#if has("rollback_steps_by_launcher")}
              <p class="muted lead">{t.stepsForHint}</p>
              {#each LAUNCHERS as l (l)}
                <Optional shown={keeps(ctx, [...at("rollback_steps_by_launcher"), l])} link={t.addStepsFor(launcherNames[l])}>
                  <SchemaField
                    {ctx}
                    schema={property(ctx.root, field("rollback_steps_by_launcher"), l)}
                    name={l}
                    path={[...at("rollback_steps_by_launcher"), l]}
                    label={t.stepsFor(launcherNames[l])}
                  />
                </Optional>
              {/each}
            {/if}
          </Fold>
        </Section>
      {/if}

      <Section title={t.parts.rare[0]} why={t.parts.rare[1]}>
        {@const set = seen("extra_exe_folders", "companion_apps", "id_source")}
        <Fold summary={set ? t.foldSet : t.foldRare} force={set}>
          {#each ["extra_exe_folders", "companion_apps", "id_source"].filter(has) as k (k)}
            <SchemaField {ctx} schema={field(k)} name={k} path={at(k)} />
          {/each}
        </Fold>
      </Section>

    {/key}
  {/if}
</div>

<style>
  .inherit { display: grid; grid-template-columns: 110px minmax(0, 1fr) auto; gap: 12px; align-items: center; }
  /* The remove button acts on the store picked beside it; its margin matches the switch's so the two line up. */
  .lead { margin: 4px 0 0; font-size: var(--fs-small); }
  .pick { display: flex; flex-wrap: wrap; gap: 0 12px; align-items: center; justify-content: space-between; }
  .pick > button { margin-top: 18px; }
  @container page (max-width: 640px) {
    .inherit { grid-template-columns: minmax(0, 1fr) auto; row-gap: 2px; }
    .inherit .muted { grid-column: 1; grid-row: 2; }
    .inherit button { grid-column: 2; grid-row: 1 / span 2; }
  }
</style>
