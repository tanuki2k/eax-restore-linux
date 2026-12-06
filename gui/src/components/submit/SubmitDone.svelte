<script lang="ts">
  import { openUrl } from "../../lib/api";
  import { summary } from "../../lib/submit";
  import { submitText as t } from "../../lib/strings";
  import Card from "../ui/Card.svelte";
  import Button from "../ui/Button.svelte";
  import type { Progress } from "./SubmitSend.svelte";

  let { items, onretry, onclose }: { items: Progress[]; onretry: () => void; onclose: () => void } = $props();
  const sums = $derived(summary(items.map((i) => ({ id: i.id, url: i.url, error: i.error }))));
  const sent = $derived(items.filter((i) => i.url));
  const failed = $derived(items.filter((i) => i.error));
</script>

<div class="col">
  {#if sums.sent > 0}
    <section class="ok">
      <h2>{t.done.sent(sums.sent)}</h2>
      <p>{t.done.thanks}</p>
    </section>
    <Card title={t.done.follow}>
      {#each sent as i (i.id)}
        <div class="row"><span>{i.name}</span><button class="link" onclick={() => i.url && void openUrl(i.url)}>{i.url?.replace("https://github.com/", "")}</button></div>
      {/each}
    </Card>
  {/if}
  {#if sums.failed > 0}
    <Card title={t.done.failed(sums.failed)}>
      {#each failed as i (i.id)}
        <div class="row"><span>{i.name}</span><span class="bad">{i.error}</span></div>
      {/each}
      <Button onclick={onretry}>{t.done.retry}</Button>
    </Card>
  {/if}
  <div><Button kind="primary" onclick={onclose}>{t.done.backToEditor}</Button></div>
</div>

<style>
  .col { display: grid; gap: 16px; max-width: 760px; }
  .ok { padding: 18px 20px; border: 1px solid var(--teal-line); border-radius: var(--r-card); background: var(--teal-bg); }
  h2 { margin: 0 0 6px; font-size: 19px; font-weight: 600; }
  p { margin: 0; color: var(--mute); }
  .row { display: flex; gap: 14px; justify-content: space-between; padding: 8px 0; border-top: 1px solid var(--line); }
  .bad { color: var(--red); }
  .link { padding: 0; border: 0; background: none; color: var(--blue); font: inherit; font-family: ui-monospace, monospace; font-size: 12.5px; cursor: pointer; }
</style>
