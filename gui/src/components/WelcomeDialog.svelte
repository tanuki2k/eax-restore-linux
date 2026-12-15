<script lang="ts">
  import { onMount } from "svelte";
  import { appIdentity, openUrl, type AppIdentity } from "../lib/api";
  import { parseNotes, pickNotes, type Block } from "../lib/notes";
  import { acknowledge, due, SHOW_WELCOME } from "../lib/welcome";
  import { strings, welcome as t } from "../lib/strings";
  import Button from "./ui/Button.svelte";
  import TextLink from "./ui/TextLink.svelte";
  import Dialog from "./ui/Dialog.svelte";

  // Bundled at build time. No file for this version (every nightly) means no Changelog card.
  const files = import.meta.glob("../../../.github/release-notes/gui-v*.md", {
    query: "?raw",
    import: "default",
    eager: true,
  }) as Record<string, string>;

  let identity: AppIdentity | null = $state(null);
  let blocks: Block[] = $state([]);

  /** `force` shows it even when this build's was already acknowledged. */
  function show(force: boolean) {
    // A failed lookup just leaves the dialog out; the app stays usable.
    appIdentity()
      .then((id) => {
        if (!force && !due(localStorage, id.key)) return;
        blocks = parseNotes(pickNotes(files, id.version) ?? "");
        identity = id;
      })
      .catch(() => {});
  }

  onMount(() => {
    show(false);
    const again = () => show(true);
    window.addEventListener(SHOW_WELCOME, again);
    return () => window.removeEventListener(SHOW_WELCOME, again);
  });

  function close() {
    if (identity) acknowledge(localStorage, identity.key);
    identity = null;
  }

  const open = (href: string) => void openUrl(href).catch(() => {});
  const notesPage = (version: string) => `https://github.com/tanuki2k/eax-restore-linux/releases/tag/gui-v${version}`;
</script>

{#if identity}
  <Dialog id="welcome-title" role="dialog" width={560} bare onclose={close}>
      <header>
        <h2 id="welcome-title">{t.title(strings.app)}</h2>
        <span class="label">{identity.label}</span>
      </header>
      <div class="body">
        <section class="card warn">
          <h3>{t.disclaimer.heading}</h3>
          {#each t.disclaimer.body as para}<p>{para}</p>{/each}
        </section>
        {#if blocks.length}
          <section class="card">
            <h3>{t.changelog.heading}</h3>
            {#each blocks as block}
              {#if block.kind === "ul"}
                <ul>
                  {#each block.items as item}
                    <li>{@render inline(item)}</li>
                  {/each}
                </ul>
              {:else}
                <p>{@render inline(block.inlines)}</p>
              {/if}
            {/each}
            {#if identity.version}
              <Button onclick={() => open(notesPage(identity!.version!))}>{t.changelog.more}</Button>
            {/if}
          </section>
        {/if}
      </div>
      <footer><Button kind="primary" onclick={close}>{t.gotIt}</Button></footer>
  </Dialog>
{/if}

{#snippet inline(parts: import("../lib/notes").Inline[])}
  {#each parts as part}
    {#if part.kind === "bold"}<strong>{part.text}</strong>
    {:else if part.kind === "link"}<TextLink onclick={() => open(part.href)}>{part.text}</TextLink>
    {:else}{part.text}{/if}
  {/each}
{/snippet}

<style>
  header { padding: 18px 22px 14px; border-bottom: 1px solid var(--line); }
  h2 { font-size: 18px; font-weight: 600; }
  .label { font-size: var(--fs-small); color: var(--mute); }
  .body { display: grid; gap: 12px; padding: 16px 22px; overflow-y: auto; }
  .card { display: grid; gap: 8px; padding: 14px 16px; border: 1px solid var(--line); border-radius: var(--r-card); background: var(--bg); font-size: var(--fs-medium); line-height: 1.5; justify-items: start; }
  .card.warn { border-color: var(--brass-line); background: var(--brass-bg); }
  h3 { font-size: var(--fs-medium); font-weight: 600; }
  ul { margin: 0; padding-left: 18px; }
  footer { display: flex; justify-content: flex-end; padding: 14px 22px; border-top: 1px solid var(--line); }
</style>
