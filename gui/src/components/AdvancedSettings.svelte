<script lang="ts">
  import Section from "./ui/Section.svelte";
  import { onMount } from "svelte";
  import { appIdentity, openPlace, openReleasesPage } from "../lib/api";
  import { advancedSettings as t } from "../lib/strings";
  import { SHOW_WELCOME } from "../lib/welcome";
  import Card from "./ui/Card.svelte";
  import Row from "./ui/Row.svelte";
  import Button from "./ui/Button.svelte";

  let label = $state("");
  let error: string | null = $state(null);

  async function run(job: Promise<void>) {
    try {
      await job;
      error = null;
    } catch (e) {
      error = String(e);
    }
  }

  onMount(() => {
    appIdentity().then((id) => (label = id.label)).catch(() => {});
  });
</script>

<Section title={t.files}>
  <Card>
    <p class="mute">{t.filesHelp}</p>
    <Row label={t.logs}><Button onclick={() => run(openPlace("logs"))}>{t.open}</Button></Row>
    <Row label={t.settingsFolder}><Button onclick={() => run(openPlace("settings"))}>{t.open}</Button></Row>
  </Card>
</Section>

<Section title={t.about}>
  <Card>
    {#if label}<Row label={t.version}><span>{label}</span></Row>{/if}
    <Row label={t.welcome} hint={t.welcomeHelp}>
      <Button onclick={() => window.dispatchEvent(new Event(SHOW_WELCOME))}>{t.showWelcome}</Button>
    </Row>
    <Row label={t.releases} hint={t.releasesHelp}>
      <Button onclick={() => run(openReleasesPage())}>{t.openReleases}</Button>
    </Row>
  </Card>
  {#if error}<p class="error" role="alert">{error}</p>{/if}
</Section>

<style>
  .mute { margin-bottom: 8px; color: var(--mute); }
  .error { color: var(--red); }
</style>
