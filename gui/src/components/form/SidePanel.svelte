<script lang="ts">
  import GameHero from "../GameHero.svelte";
  import Card from "../ui/Card.svelte";
  import IconButton from "../ui/IconButton.svelte";
  import Segmented from "../ui/Segmented.svelte";
  import JsonView from "./JsonView.svelte";
  import type { ProfileCard } from "../../lib/editorCard";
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
    cover,
    json,
    file,
    bar = false,
  }: {
    view: "preview" | "file";
    onview: (v: "preview" | "file") => void;
    onhide: () => void;
    card: ProfileCard;
    cover: string | null;
    json: string;
    file: string;
    bar?: boolean;
  } = $props();
  const t = editorText.form.side;
  const a = $derived(card.about);
</script>

<div class="head" class:bar>
  <Segmented label={t.label} options={[{ id: "preview", label: t.preview }, { id: "file", label: t.file }]} value={view} onchange={(v) => onview(v as "preview" | "file")} compact />
  <span class="cap">{view === "file" ? t.fileFor(file) : t.previewFor}</span>
  <span class="sp"></span>
  <IconButton icon="collapse" label={t.hide} onclick={onhide} />
</div>

{#if view === "file"}
  <div class="file"><JsonView value={json} /></div>
{:else}
  <div class="preview">
    <GameHero art={cover} name={card.name} via={card.via} rating={card.rating} chips={card.chips} facts={card.facts} compact />
    {#if card.issue.problem}
      <div class="issue">
        <h3>{page.knownIssue}</h3>
        <p class="pre">{card.issue.problem}</p>
        {#if card.issue.fix}
          <p class="extra"><b>{page.steps}</b></p>
          <p class="pre">{card.issue.fix}</p>
        {/if}
      </div>
    {/if}
    <Card>
      <h3>{page.about}</h3>
      {#if card.via}<p class="mute sub">{page.aboutFor(card.via)}</p>{/if}
      {#if !(a.description || a.storeDetails || a.delisted || a.patches || a.notes)}
        <p class="mute">{page.noNotes(card.name)}</p>
      {:else}
        <dl class="kv">
          {#if a.description}<dt>{page.description}</dt><dd class="pre">{a.description}</dd>{/if}
          {#if a.storeDetails || a.delisted}
            <dt>{page.storeDetails}</dt>
            <dd>{#if a.storeDetails}<p class="pre">{a.storeDetails}</p>{/if}{#if a.delisted}<p class="pre" class:mute={!!a.storeDetails}>{a.delisted}</p>{/if}</dd>
          {/if}
          {#if a.patches}<dt>{page.patches}</dt><dd class="pre">{a.patches}</dd>{/if}
          {#if a.notes}<dt>{page.notes}</dt><dd class="pre">{a.notes}</dd>{/if}
        </dl>
      {/if}
    </Card>
  </div>
{/if}

<style>
  .head { position: sticky; top: 0; z-index: 5; display: flex; gap: 12px; align-items: center; height: 44px; padding: 0 20px; border-bottom: 1px solid var(--line); background: var(--bg); color: var(--mute); font-size: var(--fs-small); }
  .cap { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .sp { flex: 1; }
  .bar { display: none; }
  .preview { display: grid; gap: 14px; padding: 16px 20px 32px; }
  .file { padding: 4px 20px 32px; }
  p { margin: 0; }
  .mute { color: var(--mute); }
  .sub { margin: -8px 0 12px; font-size: var(--fs-small); }
  .pre { max-width: 70ch; white-space: pre-line; overflow-wrap: anywhere; }
  .extra { margin-top: 6px; }
  .issue { padding: 14px 18px; border: 1px solid var(--warn-line); border-radius: var(--r-card); background: color-mix(in srgb, var(--warn) 9%, var(--bg)); }
  .issue h3 { margin-bottom: 4px; font-size: var(--fs-head); font-weight: 600; }
  .kv { display: grid; grid-template-columns: max-content minmax(0, 1fr); margin: 0; }
  .kv dt, .kv dd { padding: 12px 0; border-top: 1px solid var(--line); }
  .kv dt:first-of-type, .kv dd:first-of-type { border-top: 0; padding-top: 0; }
  .kv dt { color: var(--mute); font-size: var(--fs-small); }
  .kv dd { margin: 0; padding-left: 28px; }
</style>
