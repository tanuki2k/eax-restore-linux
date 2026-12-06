<script lang="ts">
  import { statusLabel, type StatusKind } from "../lib/api";
  import Pill from "./ui/Pill.svelte";

  let { status }: { status: StatusKind } = $props();

  const tones = { enabled: "good", ready: "warn", cant_install: "bad", not_on_pc: "none" } as const;
</script>

<Pill tone={tones[status]}>{statusLabel(status)}</Pill>
