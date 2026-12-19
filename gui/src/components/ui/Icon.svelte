<script lang="ts">
  import { ICONS, type IconName } from "../../lib/icons";

  /** An outline icon from `lib/icons.ts`, drawn in the text colour. Decorative: whatever holds it carries the name. */
  let { name, size = 16, stroke = 1.7 }: { name: IconName; size?: number; stroke?: number } = $props();
</script>

<svg viewBox="0 0 24 24" width={size} height={size} fill="none" stroke="currentColor" stroke-width={stroke} stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d={ICONS[name]} /></svg>

<style>
  svg { flex: none; }
</style>
