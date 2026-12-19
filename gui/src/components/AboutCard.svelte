<script lang="ts">
  import Card from "./ui/Card.svelte";
  import { detail as t } from "../lib/strings";

  export interface About {
    description: string;
    storeDetails: string;
    delisted: string;
    patches: { title: string; description: string; url: string; version?: string; official?: boolean }[];
    notes: string;
  }

  /** The "About this entry" card: what the database says about a game. One piece for the Library's Overview tab and the Editor's preview. */
  let { name, about, open }: { name: string; about: About; open?: (index: number) => void } = $props();
  const empty = $derived(!(about.description || about.storeDetails || about.delisted || about.patches.length || about.notes));
</script>

<Card>
  <h3>{t.about}</h3>
  <p class="mute sub">{t.aboutSource}</p>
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
      {#each [true, false] as official (official)}
        {#if about.patches.some((p) => !!p.official === official)}
          <dt>{official ? t.officialPatches : t.patches}</dt>
          <dd>
            {#each about.patches as patch, i}
              {#if !!patch.official === official}
                <div class="patch">
                  {#if open}
                    <button class="link" title={patch.url} onclick={() => open(i)}>{patch.title}</button>
                  {:else}
                    <strong>{patch.title}</strong>
                  {/if}
                  {#if patch.version}<span class="mute"> {t.patchVersion(patch.version)}</span>{/if}
                  {#if patch.description}<p class="pre">{patch.description}</p>{/if}
                </div>
              {/if}
            {/each}
          </dd>
        {/if}
      {/each}
      {#if about.notes}<dt>{t.notes}</dt><dd class="pre">{about.notes}</dd>{/if}
    </dl>
  {/if}
</Card>

<style>
  h3 { margin-bottom: 12px; font-size: var(--fs-head); font-weight: 600; }
  p { margin: 0; }
  .sub { margin: -8px 0 12px; font-size: var(--fs-small); }
  .patch + .patch { margin-top: 10px; }
  .link { display: block; max-width: 100%; padding: 0; text-align: left; overflow-wrap: anywhere; }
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
