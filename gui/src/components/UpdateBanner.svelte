<script lang="ts">
  import { onMount } from "svelte";
  import { cancelUpdate, checkUpdate, installUpdate, onUpdateProgress, openReleasesPage, restartApp, type UpdateOffer } from "../lib/api";
  import { dismiss, dismissed, offered, sizeText } from "../lib/update";
  import { updateBanner as t } from "../lib/strings";
  import Button from "./ui/Button.svelte";

  let offer: UpdateOffer | null = $state(null);
  let skipped = $state(dismissed(localStorage));
  let phase: "offer" | "installing" | "ready" | "failed" = $state("offer");
  let why = $state("");
  let done = $state(0);
  let total: number | null = $state(null);

  onMount(() => {
    // A failed or switched-off check just leaves the banner out.
    checkUpdate().then((o) => (offer = o)).catch(() => {});
    const stop = onUpdateProgress((d, t) => ((done = d), (total = t)));
    return () => void stop.then((f) => f());
  });

  function hide() {
    if (offer) dismiss(localStorage, offer.id);
    skipped = offer?.id ?? skipped;
  }

  async function install() {
    phase = "installing";
    done = 0;
    total = null;
    try {
      await installUpdate();
      phase = "ready";
    } catch (e) {
      // A download the player stopped just goes back to the offer.
      if (String(e) === "cancelled") {
        phase = "offer";
        return;
      }
      why = String(e);
      phase = "failed";
    }
  }

  async function restart() {
    try {
      await restartApp();
    } catch (e) {
      why = String(e);
      phase = "failed";
    }
  }

  const notes = () => void openReleasesPage().catch(() => {});
</script>

{#if offer && offered(offer.id, skipped)}
  <div class="banner" class:bad={phase === "failed"} class:good={phase === "ready"} role="status">
    {#if phase === "installing"}
      <span>{t.downloading(offer.label)} <small>{sizeText(done, total)}</small></span>
      <progress value={total ? done : undefined} max={total ?? undefined}></progress>
      <Button onclick={() => void cancelUpdate().catch(() => {})}>{t.cancel}</Button>
    {:else if phase === "ready"}
      <span>{t.ready(offer.label)}</span>
      <Button onclick={restart}>{t.restart}</Button>
      <Button onclick={hide}>{t.later}</Button>
    {:else if phase === "failed"}
      <span>{t.failed} <small>{why}</small></span>
      {#if offer.can_install}<Button onclick={install}>{t.retry}</Button>{/if}
      <Button onclick={notes}>{t.open}</Button>
    {:else}
      <span>{t.text} <small>{offer.can_install ? `${offer.label}.` : `${offer.label}. ${t.cantInstall}`}</small></span>
      {#if offer.can_install}
        <Button onclick={install}>{t.install}</Button>
      {:else}
        <Button onclick={notes}>{t.open}</Button>
      {/if}
      <Button onclick={hide}>{t.dismiss}</Button>
    {/if}
  </div>
{/if}

<style>
  .banner { display: flex; gap: 10px; align-items: center; padding: 8px 28px; border-bottom: 1px solid var(--line); background: var(--brass-bg); color: var(--text); font-size: 13px; }
  .banner span { flex: 1; }
  progress { flex: 0 0 200px; height: 8px; accent-color: var(--brass); }
  .banner small { color: var(--mute); margin-left: 6px; }
  .banner.good { background: color-mix(in srgb, var(--teal) 14%, transparent); }
  .banner.bad { background: color-mix(in srgb, var(--red) 14%, transparent); }
</style>
