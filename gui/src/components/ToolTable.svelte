<script lang="ts">
  import type { Snippet } from "svelte";
  import { bulkSurvey, queueBulk, type BulkTool, type GameCard } from "../lib/api";
  import { eaxUnifiedTable, soundLogTable, updateBuildsTable, vcrunTable } from "../lib/strings";
  import BulkTable, { type BulkRow, type BulkText } from "./BulkTable.svelte";

  let { tool, cards, ontray }: { tool: BulkTool; cards: GameCard[]; ontray?: (tray: Snippet | null) => void } = $props();

  const texts: Record<BulkTool, BulkText> = {
    vcrun: vcrunTable,
    eax_unified: eaxUnifiedTable,
    sound_log: soundLogTable,
    update_builds: updateBuildsTable,
  };

  async function load(): Promise<BulkRow[]> {
    const found = await bulkSurvey(tool);
    return found.map((g) => ({ key: g.key, state: g.state, why: g.why, level: g.level, levels: g.levels, logBytes: g.log_bytes, engine: g.installed ?? undefined, next: g.newest ? `Will get ${g.newest}` : undefined }));
  }
</script>

<BulkTable {cards} {ontray} text={texts[tool]} {load} queue={(key, action, level) => queueBulk(tool, action, key, level)} />
