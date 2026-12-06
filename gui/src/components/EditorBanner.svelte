<script lang="ts">
  import { editorText as t } from "../lib/strings";
</script>

<div class="banner"><b>{t.banner}</b> {t.bannerText}</div>

<style>
  .banner { padding: 10px 28px; border-bottom: 1px solid var(--line); background: var(--blue-bg); color: var(--mute); font-size: 13px; }
  b { margin-right: 8px; color: var(--blue); font-weight: 600; }
</style>
