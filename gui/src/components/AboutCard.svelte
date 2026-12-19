<script lang="ts">
  import Card from "./ui/Card.svelte";
  import { detail as t } from "../lib/strings";

  export interface About {
    description: string;
    storeDetails: string;
    delisted: string;
    patches: string;
    notes: string;
  }

  /** The "About this entry" card: what the database says about a game. One piece for the Library's Overview tab and the Editor's preview. `via` names the store the text is for. */
  let { name, via = "", about }: { name: string; via?: string; about: About } = $props();
  const empty = $derived(!(about.description || about.storeDetails || about.delisted || about.patches || about.notes));
</script>

<Card>
  <h3>{t.about}</h3>
  {#if via}<p class="mute sub">{t.aboutFor(via)}</p>{/if}
  {#if empty}
    <p class="mute">{t.noNotes(name)}</p>
  {:else}
    <dl class="kv">
      {#if about.description}<dt>{t.description}</dt><dd class="pre">{about.description}</dd>{/if}
      {#if about.storeDetails || about.delisted}
        <dt>{t.storeDetails}</dt>
        <dd>
          {#if about.storeDetails}<p class="pre">{about.storeDetails}</p>{/if}
          {#if about.delisted}<p class="pre" class:mute={!!about.storeDetails}>{about.delisted}</p>{/if}
        </dd>
      {/if}
      {#if about.patches}<dt>{t.patches}</dt><dd class="pre">{about.patches}</dd>{/if}
      {#if about.notes}<dt>{t.notes}</dt><dd class="pre">{about.notes}</dd>{/if}
    </dl>
  {/if}
</Card>

<style>
  h3 { margin-bottom: 12px; font-size: var(--fs-head); font-weight: 600; }
  p { margin: 0; }
  .sub { margin: -8px 0 12px; font-size: var(--fs-small); }
  .pre { max-width: 70ch; white-space: pre-line; overflow-wrap: anywhere; }
  .kv { display: grid; grid-template-columns: max-content minmax(0, 1fr); margin: 0; }
  .kv dt, .kv dd { padding: 12px 0; border-top: 1px solid var(--line); font-size: inherit; }
  .kv dt:first-of-type, .kv dd:first-of-type { border-top: 0; padding-top: 0; }
  .kv dd { margin: 0; padding-left: 28px; font-weight: 400; }
  /* The label column keeps its full width otherwise, which leaves the value too thin to read. */
  @container (max-width: 640px) {
    .kv { grid-template-columns: minmax(0, 1fr); }
    .kv dt { padding-bottom: 0; }
    .kv dd { border-top: 0; padding: 4px 0 12px; }
  }
</style>
