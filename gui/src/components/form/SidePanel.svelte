<script lang="ts">
  import GameHero from "../GameHero.svelte";
  import AboutCard from "../AboutCard.svelte";
  import KnownIssue from "../KnownIssue.svelte";
  import IconButton from "../ui/IconButton.svelte";
  import Segmented from "../ui/Segmented.svelte";
  import JsonView from "./JsonView.svelte";
  import type { ProfileCard, StoreKey } from "../../lib/editorCard";
  import { detail as page, editorText } from "../../lib/strings";

  /**
   * The column beside the form: the Library's page for this profile as a player would see it, or the file as it will be
   * written. With `bar` (a page too narrow for two columns) the page's own switch picks the view, so this one's head hides.
   */
  let {
    view,
    onview,
    onhide,
    card,
    stores,
    onstore,
    cover,
    json,
    file,
    bar = false,
    onchangecover,
  }: {
    view: "preview" | "file";
    onview: (v: "preview" | "file") => void;
    onhide: () => void;
    card: ProfileCard;
    /** The stores the profile has; the switch shows only when there are two. */
    stores: StoreKey[];
    onstore: (k: StoreKey) => void;
    cover: string | null;
    json: string;
    file: string;
    bar?: boolean;
    onchangecover?: () => void;
  } = $props();
  const t = editorText.form.side;
  const storeOptions = $derived(stores.map((k) => ({ id: k, label: editorText.stores[k] })));
</script>

<div class="head" class:bar>
  <Segmented label={t.label} options={[{ id: "preview", label: t.preview, icon: "eye" }, { id: "file", label: t.file, icon: "file" }]} value={view} onchange={(v) => onview(v as "preview" | "file")} compact />
  {#if view === "preview" && stores.length > 1}<Segmented label={t.storeLabel} options={storeOptions} value={card.store ?? ""} onchange={(k) => onstore(k as StoreKey)} compact />{/if}
  <span class="cap" title={view === "file" ? file : undefined}>{view === "file" ? file : ""}</span>
  <IconButton icon="collapse" label={t.hide} onclick={onhide} />
</div>

{#if view === "file"}
  <div class="file"><JsonView value={json} /></div>
{:else}
  <div class="preview">
    {#if bar && stores.length > 1}<div class="stores"><Segmented label={t.storeLabel} options={storeOptions} value={card.store ?? ""} onchange={(k) => onstore(k as StoreKey)} compact /></div>{/if}
    <GameHero art={cover} name={card.name} via={card.via} rating={card.rating} chips={card.chips} facts={card.facts} compact {onchangecover} />
    {#if card.issue.problem}<KnownIssue problem={card.issue.problem} fix={card.issue.fix} />{/if}
    <AboutCard name={card.name} about={card.about} />
  </div>
{/if}

<style>
  .head { position: sticky; top: 0; z-index: 5; display: flex; gap: 12px; align-items: center; height: 44px; padding: 0 20px; border-bottom: 1px solid var(--line); background: var(--bg); color: var(--mute); font-size: var(--fs-small); }
  /* The file name can be long: it gives way, never the switch or the hide button. */
  .head :global(.seg) { flex: none; }
  .stores { display: flex; }
  .cap { flex: 1 1 0; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .bar { display: none; }
  .preview { display: grid; gap: 14px; padding: 16px 20px 32px; }
  .file { padding: 4px 20px 32px; }
</style>
